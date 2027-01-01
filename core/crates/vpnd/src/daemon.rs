// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, broadcast, mpsc};
use tokio_util::sync::CancellationToken;
use vpn_core::Profile;
use vpn_core::connect::{self, Session, SwitchOutcome};
use vpn_core::parse::{ImportReport, fetch_subscription_meta, import_text};
use vpn_core::routing::Routing;
use vpn_core::sysproxy::SystemProxy;
use vpn_core::tester::{self, Outcome, TestOptions};
use vpn_core::xray::config::{Credentials, LocalInbound, Tuning};
use vpn_core::xray::core::CoreStore;
use vpn_core::xray::process::CoreEvent;
use vpn_ipc::*;

use crate::subs::{self, Subscription};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Results {
    ping: Option<LastResult>,
    real: Option<LastResult>,
    tested_at: Option<u64>,
    #[serde(default)]
    via_vpn: bool,
    /// Answered from the real adapter while another VPN was on, so that VPN's kill switch doesn't block it.
    #[serde(default)]
    direct_around_vpn: bool,
    #[serde(default)]
    speed: Option<SpeedResult>,
    #[serde(default)]
    speed_at: Option<u64>,
    /// The way past the filter that made it work on this network when it failed as it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    split: Option<vpn_core::antifilter::Step>,
    /// How reliably it worked on this network, from 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    steady: Option<f32>,
}

struct Testing {
    kind: TestKind,
    done: usize,
    total: usize,
    started_at: u64,
    cancel: CancellationToken,
    /// Every server this run has tested or will test.
    planned: std::collections::HashSet<String>,
    /// The ones without a result yet, so a joining request doesn't test one twice.
    waiting: std::collections::HashSet<String>,
    /// Servers from requests that joined this run. Delay tests of them start at once, beside the ones running.
    /// Speed tests share the line, so theirs wait for the ones before.
    queue: Vec<(Vec<Profile>, Option<usize>)>,
    /// The parts the run is testing now, each of which can be stopped on its own.
    batches: Vec<Batch>,
    /// Tells the run that `queue` has something.
    joined: Arc<tokio::sync::Notify>,
    /// The turns of all its delay tests together.
    turns: Arc<tokio::sync::Semaphore>,
    /// Requests that couldn't join. They start as fresh runs when this one ends, in this order.
    next: Vec<NextTest>,
    /// A speed run that a delay test cut short. The servers still waiting are measured after that test.
    paused: bool,
    /// Servers whose real test failed in this run and was saved, for the removal after a test.
    failed: std::collections::HashSet<String>,
    /// Servers that passed a real test in this run, the latest last.
    passed: Vec<String>,
    /// Servers tested a second time, since only those may be removed after a test.
    rechecked: std::collections::HashSet<String>,
    /// The servers that passed stopped answering before or during the second round, so nothing is removed.
    net_lost: bool,
    /// Servers with a try that failed while the network was gone or traffic was blocked. A second try can end long
    /// after that, so it's noted at once.
    doubtful: std::collections::HashSet<String>,
    /// Set for a run the engine started on its own schedule: the server that was live then. The user's own
    /// tests cancel such a run.
    background: Option<String>,
}

impl Testing {
    fn new(kind: TestKind, ids: impl IntoIterator<Item = String>, turns: usize) -> Self {
        let planned: std::collections::HashSet<String> = ids.into_iter().collect();
        Self {
            kind,
            done: 0,
            total: planned.len(),
            started_at: now_ms(),
            cancel: CancellationToken::new(),
            waiting: planned.clone(),
            planned,
            queue: Vec::new(),
            batches: Vec::new(),
            joined: Default::default(),
            turns: Arc::new(tokio::sync::Semaphore::new(turns.max(1))),
            next: Vec::new(),
            paused: false,
            failed: Default::default(),
            passed: Vec::new(),
            rechecked: Default::default(),
            net_lost: false,
            doubtful: Default::default(),
            background: None,
        }
    }

    /// Notes a part of the run as started, without the servers whose test was stopped meanwhile.
    fn start_batch(&mut self, list: &mut Vec<Profile>, concurrency: Option<usize>) -> CancellationToken {
        list.retain(|p| self.waiting.contains(&p.id));
        let cancel = self.cancel.child_token();
        self.batches.push(Batch { ids: list.iter().map(|p| p.id.clone()).collect(), concurrency, cancel: cancel.clone() });
        cancel
    }

    /// Counts a result, once for each server. Says whether the run still waited for it.
    fn count(&mut self, id: &str) -> bool {
        let waited = self.waiting.remove(id);
        self.done += usize::from(waited);
        waited
    }
}

struct Batch {
    ids: std::collections::HashSet<String>,
    concurrency: Option<usize>,
    cancel: CancellationToken,
}

struct NextTest {
    ids: Option<Vec<String>>,
    kind: TestKind,
    concurrency: Option<usize>,
}

#[derive(Debug, PartialEq)]
enum TestJoin {
    Start,
    Join,
    AfterCancelled,
    /// A speed run makes way for a delay test, which takes seconds, and goes on after it.
    Pause,
    After,
}

fn test_join(running: Option<(&TestKind, bool)>, kind: &TestKind) -> TestJoin {
    match running {
        None => TestJoin::Start,
        Some((_, true)) => TestJoin::AfterCancelled,
        Some((k, false)) if k == kind => TestJoin::Join,
        Some((TestKind::Speed, false)) => TestJoin::Pause,
        Some(_) => TestJoin::After,
    }
}

/// Adds a request to the ones waiting, to the one of its kind when there is one.
fn add_next(next: &mut Vec<NextTest>, new: NextTest) {
    match next.iter_mut().find(|o| o.kind == new.kind) {
        Some(o) => {
            o.ids = match (o.ids.take(), new.ids) {
                (Some(mut a), Some(b)) => {
                    for id in b {
                        if !a.contains(&id) {
                            a.push(id);
                        }
                    }
                    Some(a)
                }
                _ => None,
            };
            o.concurrency = new.concurrency.or(o.concurrency);
        }
        None => next.push(new),
    }
}

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub system_proxy: bool,
    pub routing: Routing,
    pub test_concurrency: usize,
    pub test_timeout_secs: u64,
    pub probe_url: String,
    pub auto_switch: bool,
    /// Which servers a move TunRay makes on its own may end on.
    pub switching: switching::SwitchRules,
    /// Fixed local ports, kept across switches so apps pointed at them carry on.
    pub socks_port: u16,
    pub http_port: u16,
    pub local_auth: bool,
    pub allow_lan: bool,
    /// On a phone the ports are random unless this is on, because any app there could look for fixed ones.
    pub fixed_ports: bool,
    pub mux: bool,
    pub log_level: String,
    /// Windows proxy exceptions, semicolon separated, as Windows writes them.
    pub bypass: String,
    /// Hours between automatic subscription updates. 0 turns them off.
    pub sub_auto_hours: u32,
    pub sub_via_proxy: bool,
    /// "off", "last" or "fastest".
    pub connect_on_launch: String,
    pub last_server: Option<String>,
    pub vpn_mode: bool,
    /// Pick VPN mode each time TunRay opens. Off keeps the mode used last, as does an update from before this setting.
    #[serde(default)]
    pub open_in_vpn: bool,
    /// DNS server the VPN adapter hands out. Xray answers it through the proxy.
    pub vpn_dns: String,
    /// Remove servers that failed once a full real test finishes, if any server worked.
    pub remove_failed_after_test: bool,
    pub test_after_import: bool,
    /// VPN mode's kill switch: traffic outside the tunnel is blocked from the start until the user disconnects, also
    /// while VPN mode drops and reconnects.
    pub kill_switch: bool,
    /// With the kill switch, traffic to the local network still goes through.
    pub kill_switch_lan: bool,
    /// Where speed tests download from. `{bytes}` becomes the size. Contacted only when the user runs a speed test.
    pub speed_url: String,
    /// Megabytes a speed test downloads at most, and the seconds it may take.
    pub speed_mb: u32,
    pub speed_secs: u64,
    /// Split the TLS hello of every TLS or REALITY connection, with these ranges. The ranges stay while it's off.
    pub fragment: bool,
    pub fragment_settings: vpn_core::antifilter::Fragment,
    /// TLS fingerprint for links that name none. Empty keeps Xray's own, as before this setting existed.
    pub default_fingerprint: String,
    /// The F&F preset for TLS servers: two chained splits, Go's own TLS and a fixed cipher list.
    pub ff: bool,
    /// Minutes between real tests of the live server's group while connected: 0 (off), 15, 30 or 60.
    pub retest_minutes: u32,
    /// After a background retest, move to a server that answered much faster than the live one.
    pub switch_to_faster: bool,
    /// Look for WARP connections that work on each network on its own, and keep the WARP servers set to them.
    pub warp_scout: bool,
    /// The country WARP comes out in, through a server there. Empty: the user's own.
    pub warp_country: String,
    /// Real tests also move a little data each way through servers that answer, and fail those whose data stalls.
    pub check_flow: bool,
    /// A server that fails a real test is tried again with the TLS split and with F&F, and what works is kept for it
    /// on that network.
    pub try_splits: bool,
    /// Which defaults the file has seen. Files from before 0.2.11 have none.
    #[serde(default)]
    pub settings_rev: u32,
}

/// Raised when a default changes for files that already exist. 1: the background retest runs every 15 minutes. 2: a phone
/// tests more servers at once. 3: so does a PC.
const SETTINGS_REV: u32 = 3;

/// How many servers are tested at once. One Xray carries them all, so more cost little.
const AT_ONCE: usize = 48;

impl Settings {
    /// The phone's VPN doesn't need the Windows service: the live core carries it in app-port mode.
    fn fit_platform(&mut self) {
        if cfg!(target_os = "android") {
            self.vpn_mode = false;
            self.system_proxy = false;
            self.allow_lan &= self.fixed_ports;
            self.local_auth |= !self.fixed_ports;
        }
    }

    fn upgrade(&mut self) {
        if self.settings_rev < 1 && self.retest_minutes == 0 {
            self.retest_minutes = 15;
        }
        let raised = if cfg!(target_os = "android") { 2 } else { 3 };
        if self.settings_rev < raised && self.test_concurrency == 16 {
            self.test_concurrency = AT_ONCE;
        }
        self.settings_rev = SETTINGS_REV;
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            system_proxy: false,
            routing: Routing::default(),
            test_concurrency: AT_ONCE,
            test_timeout_secs: 6,
            probe_url: tester::DEFAULT_PROBE.into(),
            auto_switch: true,
            switching: Default::default(),
            // Off v2rayN's 10808/10809, so both apps can run side by side.
            socks_port: 10880,
            http_port: 10881,
            local_auth: true,
            allow_lan: false,
            fixed_ports: false,
            mux: false,
            log_level: "warning".into(),
            bypass: vpn_core::sysproxy::BYPASS.into(),
            sub_auto_hours: 12,
            sub_via_proxy: true,
            connect_on_launch: "off".into(),
            last_server: None,
            // New installs start in VPN mode. Existing settings files keep their choice.
            vpn_mode: true,
            open_in_vpn: true,
            vpn_dns: "1.1.1.1".into(),
            remove_failed_after_test: false,
            test_after_import: true,
            kill_switch: false,
            kill_switch_lan: true,
            speed_url: tester::DEFAULT_SPEED_URL.into(),
            speed_mb: 10,
            speed_secs: 10,
            fragment: false,
            fragment_settings: vpn_core::antifilter::Fragment::default(),
            default_fingerprint: String::new(),
            ff: false,
            retest_minutes: 15,
            switch_to_faster: false,
            warp_scout: true,
            warp_country: String::new(),
            check_flow: true,
            try_splits: true,
            settings_rev: SETTINGS_REV,
        }
    }
}

/// The intervals the background retest offers, in minutes. 0 is off.
const RETEST_CHOICES: [u32; 4] = [0, 15, 30, 60];
/// A background run tests this many servers at once, so it stays light next to the live connection.
const RETEST_CONCURRENCY: usize = 4;

/// New subscription options from an EditSub. None leaves one as it is, and an empty string clears it.
#[derive(Debug, Default)]
pub struct SubOptions {
    pub user_agent: Option<String>,
    pub filter: Option<String>,
    /// A server id. Empty goes back to none.
    pub entry: Option<String>,
    pub device_id: Option<bool>,
}

/// Checks and tidies settings from the window or a backup. Values out of range are clamped, and ones that can't
/// work are refused with the reason.
pub(crate) fn check_settings(next: &mut Settings) -> Result<()> {
    next.fit_platform();
    for r in &mut next.routing.rules {
        r.matcher = vpn_core::routing::normalize(&r.matcher).map_err(|e| anyhow::anyhow!("{e}"))?;
        if r.id.is_empty() {
            r.id = format!("r{:x}", now_ms() ^ (r.matcher.len() as u64) << 40);
        }
    }
    next.test_concurrency = next.test_concurrency.clamp(1, 64);
    next.test_timeout_secs = next.test_timeout_secs.clamp(2, 30);
    next.sub_auto_hours = next.sub_auto_hours.min(24 * 7);
    if next.socks_port < 1024 || next.http_port < 1024 || next.socks_port == next.http_port {
        bail!("Pick two different local ports from 1024 to 65535");
    }
    if !["debug", "info", "warning", "error", "none"].contains(&next.log_level.as_str()) {
        next.log_level = "warning".into();
    }
    if !["off", "last", "fastest"].contains(&next.connect_on_launch.as_str()) {
        next.connect_on_launch = "off".into();
    }
    next.switching.check();
    next.warp_country = vpn_core::country::normal(&next.warp_country).unwrap_or_default();
    next.bypass = next.bypass.split([';', ',', '\n']).map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(";");
    let probe_ok = url::Url::parse(&next.probe_url).is_ok_and(|u| matches!(u.scheme(), "https" | "http") && u.host_str().is_some_and(|h| !h.is_empty()));
    if !probe_ok {
        bail!("The test address has to be a full web address, such as https://www.gstatic.com/generate_204");
    }
    next.speed_url = next.speed_url.trim().to_string();
    if !speed_url_ok(&next.speed_url) {
        bail!("The speed test address has to be a full web address, such as https://speed.cloudflare.com/__down?bytes={{bytes}}");
    }
    next.speed_mb = next.speed_mb.clamp(1, 100);
    next.speed_secs = next.speed_secs.clamp(3, 60);
    next.fragment_settings.validate().map_err(anyhow::Error::msg)?;
    if !vpn_core::antifilter::valid_fingerprint(&next.default_fingerprint) {
        bail!("That TLS fingerprint isn't one Xray knows");
    }
    next.retest_minutes = RETEST_CHOICES.into_iter().find(|&m| m >= next.retest_minutes).unwrap_or(60);
    Ok(())
}

/// The Windows proxy, with `tunrayd --restore-proxy` set to run at the next sign-in while TunRay holds it.
pub fn proxy_with_sign_in_restore(proxy: SystemProxy) -> SystemProxy {
    match std::env::current_exe() {
        Ok(exe) => proxy.restore_at_sign_in(vpn_core::sysproxy::RUN_ONCE_KEY, restore_command(exe)),
        Err(_) => proxy,
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn restore_command(exe: PathBuf) -> String {
    // An AppImage's programs sit in a mount that is gone after a restart, so its own file is named.
    let program = std::env::var_os("APPIMAGE").map_or(exe, PathBuf::from);
    vpn_core::unixproxy::sign_in_text(&program, "--restore-proxy")
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn restore_command(exe: PathBuf) -> String {
    format!("\"{}\" --restore-proxy", exe.display())
}

/// Goes wherever Windows routes it, which in VPN mode is the tunnel.
async fn direct_probe(url: &str) -> Option<u32> {
    let client = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(6)).build().ok()?;
    let start = std::time::Instant::now();
    let r = client.get(url).send().await.ok()?;
    r.status().is_success().then(|| start.elapsed().as_millis() as u32)
}

/// The test's download address is checked with the size filled in, so `{bytes}` doesn't make it invalid.
fn speed_url_ok(template: &str) -> bool {
    url::Url::parse(&tester::speed_url(template, 1)).is_ok_and(|u| matches!(u.scheme(), "https" | "http") && u.host_str().is_some_and(|h| !h.is_empty()))
}

/// How every connection is shaped, for tests and connects alike.
fn shaping(s: &Settings) -> vpn_core::antifilter::Shaping {
    vpn_core::antifilter::Shaping { fragment: s.fragment.then(|| s.fragment_settings.clone()), fingerprint: s.default_fingerprint.clone(), ff: s.ff }
}

/// Said when a server's splits or cipher suites would go to a service from before them, which would drop them.
const FINALMASK_OLD_SERVICE: &str = "This server's TLS split, F&F or cipher suites need a newer TunRay service in VPN mode";

/// Said when a server needs a decoy but the installed service has no relay for it.
const DECOY_OLD_SERVICE: &str = "This server connects with a decoy on this network, which needs a newer TunRay service in VPN mode";

/// Whether the copy sent to the service carries fields only a newer service passes to Xray.
fn needs_finalmask(wire: &Profile) -> bool {
    ["fm", "cs", "cp"].iter().any(|k| wire.extra.get(*k).is_some_and(|v| !v.is_empty()))
}

/// Said when the TLS hello split is on but the installed service is from before it.
const FRAGMENT_OLD_SERVICE: &str = "Splitting the TLS hello in VPN mode needs a newer TunRay service";

/// The split a VPN-mode Start asks for. Sent only to a service that knows the field, since an older one refuses the
/// whole Start. Without it the server would be dialled in a way the user turned off. A server the split doesn't apply
/// to (OpenVPN, Hysteria2, plain) starts without it on any service.
fn fragment_for_start(s: &Settings, p: &Profile, service_version: u32) -> Result<Option<vpn_core::antifilter::Fragment>, String> {
    if !s.fragment || !vpn_core::antifilter::fragment_applies(p) {
        return Ok(None);
    }
    if service_version < vpn_svc::proto::FRAGMENT_VERSION {
        return Err(format!("{FRAGMENT_OLD_SERVICE}. Reinstall TunRay to update it, or turn the split off in Settings, under Censorship."));
    }
    Ok(Some(s.fragment_settings.clone()))
}

/// Said when a SOCKS or HTTP server is used in VPN mode but the installed service is from before them.
const PROXY_OLD_SERVICE: &str = "SOCKS and HTTP servers in VPN mode need a newer TunRay service";

fn is_proxy_server(p: &Profile) -> bool {
    matches!(p.protocol, vpn_core::model::Protocol::Socks { .. } | vpn_core::model::Protocol::Http { .. })
}

/// Said when a WARP server, or a server behind an entry server, is used in VPN mode with a service from before them.
const MASQUE_OLD_SERVICE: &str = "WARP servers and entry servers in VPN mode need a newer TunRay service";

/// A WARP MASQUE server, or one reached through an entry server: only a service from 0.2.11 on can read it.
fn needs_masque_service(p: &Profile) -> bool {
    matches!(p.protocol, vpn_core::model::Protocol::Masque { .. }) || vpn_core::chain::entry_of(p).is_some()
}

/// An older service can't read a SOCKS, HTTP or WARP server, or an entry server, so the Start is refused here with
/// the reason.
fn proxy_server_check(p: &Profile, service_version: u32) -> Result<(), String> {
    if (is_proxy_server(p) || vpn_core::chain::entry_of(p).is_some_and(|e| is_proxy_server(&e))) && service_version < vpn_svc::proto::PROXY_SERVER_VERSION {
        return Err(format!("{PROXY_OLD_SERVICE}. Reinstall TunRay to update it, or use App ports or Whole PC with this server."));
    }
    if needs_masque_service(p) && service_version < vpn_svc::proto::MASQUE_VERSION {
        return Err(format!("{MASQUE_OLD_SERVICE}. Reinstall TunRay to update it, or use App ports or Whole PC with this server."));
    }
    Ok(())
}

/// Said by a server that always goes through an entry server, once that one is removed.
const ENTRY_GONE: &str = "Its entry server was removed, and it never connects without one. Pick another entry server, or none.";

/// What makes a server fail whatever the error says: an entry server that is gone, an IPv6 address on a connection without IPv6, or a link that
/// turns certificate checks off.
fn known_reason(p: &Profile) -> Option<&'static str> {
    unreachable_reason(p).or_else(|| vpn_core::certpin::insecure_reason(p))
}

/// The same for a server whose port can't even be reached.
fn unreachable_reason(p: &Profile) -> Option<&'static str> {
    if vpn_core::chain::entry_of(p).is_some_and(|e| vpn_core::chain::is_dead_end(&e)) {
        return Some(ENTRY_GONE);
    }
    vpn_core::netenv::lacks_ipv6(&vpn_core::chain::dialled(p).address).then_some(vpn_core::netenv::NO_IPV6)
}

/// A failure with its likely cause named, when the server itself shows one.
fn with_known_reason(p: &Profile, why: String) -> String {
    match known_reason(p) {
        Some(r) if !why.contains(r) => format!("{why} {r}"),
        _ => why,
    }
}

/// Whether a speed test runs now or carries on after the test that paused it.
fn speed_ahead(t: &Testing) -> bool {
    (t.kind == TestKind::Speed && (t.paused || !t.cancel.is_cancelled())) || t.next.iter().any(|n| n.kind == TestKind::Speed)
}

/// Settings for one speed test.
fn speed_options(s: &Settings, concurrency: Option<usize>, hold: Option<tokio::sync::watch::Receiver<bool>>) -> tester::SpeedOptions {
    tester::SpeedOptions {
        url: s.speed_url.clone(),
        max_bytes: s.speed_mb as u64 * 1_000_000,
        max_time: std::time::Duration::from_secs(s.speed_secs),
        concurrency: concurrency.unwrap_or(1).clamp(1, 4),
        hold,
        interface: None,
        shaping: shaping(s),
        quick: cfg!(target_os = "android"),
        progress: None,
    }
}

fn to_speed(o: tester::SpeedOutcome) -> Option<SpeedResult> {
    match o {
        tester::SpeedOutcome::Ok { bytes_per_sec, bytes, ms } => Some(SpeedResult::Ok { bytes_per_sec, bytes, ms }),
        tester::SpeedOutcome::Failed { reason } => Some(SpeedResult::Failed { reason }),
        tester::SpeedOutcome::Unsupported { reason } => Some(SpeedResult::Unsupported { reason }),
        tester::SpeedOutcome::Cancelled => None,
    }
}

const OPENVPN_SPEED: &str = "OpenVPN servers run in VPN mode only, so their speed can be tested only while connected";

/// A server that carries traffic but not VPN mode's lookups, as the app says it. The test says the same, and both
/// carry the `server_dns` cause.
fn server_dns_reason() -> String {
    format!("{}.", vpn_core::tester::LOOKUPS_FAILED)
}

/// Why getting WARP keys failed, in words the window shows. Cloudflare's own answer is kept in the log.
fn warp_failure(e: &anyhow::Error) -> String {
    let text = format!("{e:#}");
    if text.contains("couldn't be reached") {
        "Cloudflare's WARP registration couldn't be reached. It's filtered on some networks: connect to a server first, then try again, and TunRay asks through it.".into()
    } else {
        format!("Cloudflare didn't give WARP keys: {}", plain_error(&text))
    }
}

/// The full error text still goes to the log. A start that failed on this PC is kept as it is: the words Xray adds
/// to it ("unable to set DNS", "unexpected EOF") would otherwise read as a fault of the server.
pub fn plain_error(e: &str) -> String {
    let l = e.to_ascii_lowercase();
    if l.contains("address already in use") || l.contains("only one usage") {
        return "A local port is already taken by another app. Pick other ports in Settings.".into();
    }
    if local_failure(e) {
        return e.to_string();
    }
    if l.contains(&vpn_svc::proto::SERVER_DNS_FAILED.to_ascii_lowercase()) {
        return server_dns_reason();
    }
    // The handshake that failed went to a test address through the tunnel, not to the server.
    if e.contains(vpn_svc::proto::OVPN_NO_TRAFFIC) {
        return format!("{}.", vpn_svc::proto::OVPN_NO_TRAFFIC);
    }
    let why = if l.contains("handshake") || l.contains("eof") || l.contains("reset") {
        "The server closed the connection during the handshake. It may be blocked on this network or busy right now."
    } else if l.contains("timed out") || l.contains("timeout") || l.contains("deadline") {
        "It didn't answer in time."
    } else if l.contains("refused") {
        "It refused the connection."
    } else if l.contains("dns") || l.contains("resolve") || l.contains("no such host") {
        "Its address couldn't be found."
    } else if l.contains("http 4") || l.contains("http 5") {
        "The test address answered with an error. Try another test address in Settings."
    } else if l.contains("address already in use") || l.contains("only one usage") {
        "A local port is already taken by another app. Pick other ports in Settings."
    } else {
        return e.to_string();
    };
    why.to_string()
}

const EMPTY_SUB: &str = "The provider sent an empty list, so it has no servers for this link right now";

/// An empty list, with what its comments say about it.
fn empty_sub(text: &str) -> String {
    match vpn_core::parse::empty_list_says(text) {
        Some(said) => format!("The provider sent no servers: {said}"),
        None => EMPTY_SUB.to_string(),
    }
}

/// The first route that gets the list. When none does, a provider's own answer counts more than a route that never
/// reached it, whichever came last.
async fn first_answer<T>(tries: impl Iterator<Item = impl Future<Output = Result<T>>>) -> Result<T> {
    use futures::StreamExt;
    let mut tries: futures::stream::FuturesUnordered<_> = tries.collect();
    let mut why: Option<anyhow::Error> = None;
    while let Some(r) = tries.next().await {
        match r {
            Ok(t) => return Ok(t),
            Err(e) if why.as_ref().is_some_and(|w| w.is::<vpn_core::parse::SubRefused>()) => drop(e),
            Err(e) => why = Some(e),
        }
    }
    Err(why.unwrap_or_else(|| anyhow::anyhow!("no route to try")))
}

/// The files picked together with a .ovpn file, decoded. The window sends at most a little over 64 KB of each, and
/// only the ones the config names are used.
fn sibling_files(siblings: &[SiblingFile]) -> Result<Vec<vpn_core::parse::ovpn::OvpnFile>> {
    use base64::Engine;
    if siblings.len() > 32 {
        bail!("Too many files were picked together with the .ovpn file. Pick the .ovpn file with only its certificate and key files");
    }
    let mut total = 0usize;
    let mut files = Vec::with_capacity(siblings.len());
    for f in siblings {
        let bytes = base64::engine::general_purpose::STANDARD.decode(f.base64.trim()).with_context(|| format!("{} couldn't be read", f.name))?;
        total += bytes.len();
        if total > 4 * 1024 * 1024 {
            bail!("The files picked together with the .ovpn file are too large");
        }
        files.push(vpn_core::parse::ovpn::OvpnFile { name: f.name.clone(), bytes });
    }
    Ok(files)
}

/// The OpenVPN password is unprotected only for the hand-over to the service. The config is sanitised again
/// so a server imported by an older version still passes the service's check.
fn plain_sign_in(p: &Profile) -> Result<Profile> {
    let mut p = p.clone();
    if let vpn_core::model::Protocol::OpenVpn { config, auth, .. } = &mut p.protocol {
        let fresh = vpn_core::parse::ovpn::parse_ovpn(config, None).map_err(|e| anyhow::anyhow!("This OpenVPN config can't be used: {e}"))?;
        if let vpn_core::model::Protocol::OpenVpn { config: clean, .. } = fresh.profile.protocol {
            *config = clean;
        }
        if let Some(a) = auth
            && vpn_core::secret::is_protected(&a.password)
        {
            a.password = vpn_core::secret::unprotect(&a.password)?;
        }
    }
    Ok(p)
}

#[derive(Debug, PartialEq)]
enum ModeAction {
    Nothing,
    EndOpenVpn,
    Reopen(String),
    /// A connect in the old mode is running, so the server goes again in the new mode once it's done.
    AfterConnect(String),
}

/// What a VPN mode switch does to the connection. Only a real change of mode reconnects, and a connect that's still
/// running is never replaced by the server it's leaving.
fn vpn_mode_action(enabled: bool, was: bool, connecting: bool, target: Option<&str>, session: Option<&str>, vpn: Option<&str>, ovpn: impl Fn(&str) -> bool) -> ModeAction {
    if connecting {
        return match target {
            Some(id) if ovpn(id) && !enabled => ModeAction::EndOpenVpn,
            Some(id) if enabled != was => ModeAction::AfterConnect(id.to_string()),
            _ => ModeAction::Nothing,
        };
    }
    let Some(id) = session.or(vpn) else { return ModeAction::Nothing };
    if ovpn(id) && !enabled {
        return ModeAction::EndOpenVpn;
    }
    if enabled == vpn.is_some() { ModeAction::Nothing } else { ModeAction::Reopen(id.to_string()) }
}

/// A start that failed on this PC (the engine, its ports or the service), where a check of the server's network
/// would point at the wrong thing.
fn local_failure(detail: &str) -> bool {
    [
        "did not open port",
        "Xray stopped while starting",
        "Xray rejected the config",
        "failed its integrity check",
        "VPN adapter did not come up",
        "so VPN mode would not carry",
        "DNS lookups through the VPN adapter failed",
        "TunRay service",
        "needs TunRay installed",
        "local port is already taken",
        vpn_svc::proto::ADAPTER_NEEDS_RESTART,
        vpn_svc::proto::ADAPTER_TRAFFIC_FAILED,
        vpn_svc::proto::FIREWALL_BLOCKED,
        vpn_svc::proto::OVPN_ROUTES_MISSING,
        "VPN adapter couldn't be created",
        "VPN adapter did not come up",
        "adapter is already up in another process",
        "wintun.dll",
        "No free private subnet",
        "OpenVPN couldn't be started",
        "OpenVPN isn't installed",
        "doesn't match the pinned",
        "No pinned Xray core",
        "could not secure its data folder",
        "route to the OpenVPN server",
        concat!(vpn_core::os_name!(), " couldn't look up the route"),
        vpn_svc::proto::KILL_SWITCH_CHAINED,
        vpn_svc::proto::KILL_SWITCH_OTHER_VPN,
        vpn_svc::proto::KILL_SWITCH_FAILED,
        KILL_SWITCH_OLD_SERVICE,
        FRAGMENT_OLD_SERVICE,
        FINALMASK_OLD_SERVICE,
        DECOY_OLD_SERVICE,
        PROXY_OLD_SERVICE,
        MASQUE_OLD_SERVICE,
    ]
    .iter()
    .any(|m| detail.contains(m))
}

/// The app's view of a step the service's start has reached.
fn start_stage(s: vpn_svc::proto::StartStage) -> StartStage {
    use vpn_svc::proto::StartStage as S;
    match s {
        S::Address { n, of } => StartStage::Address { n, of },
        S::SigningIn => StartStage::SigningIn,
        S::Refused { n, of } => StartStage::Refused { n, of },
    }
}

/// Said when the kill switch is on but the installed service is from before it.
const KILL_SWITCH_OLD_SERVICE: &str = "The kill switch needs a newer TunRay service";

/// What a VPN-mode Start asks of the kill switch. The field is only sent to a service that knows it, since an older
/// one refuses the whole Start, and VPN mode doesn't start without the kill switch the user turned on.
fn kill_options(s: &Settings, service_version: u32) -> Result<Option<vpn_svc::proto::KillOptions>, String> {
    if !s.kill_switch {
        return Ok(None);
    }
    if service_version < vpn_svc::proto::KILL_SWITCH_VERSION {
        return Err(format!("{KILL_SWITCH_OLD_SERVICE}. Reinstall TunRay to update it, or turn the kill switch off."));
    }
    Ok(Some(vpn_svc::proto::KillOptions { allow_lan: s.kill_switch_lan }))
}

/// How long to wait before each try at starting VPN mode again after it dropped or couldn't start.
fn blocked_retry_wait(round: u32) -> std::time::Duration {
    std::time::Duration::from_secs(match round {
        0 => 3,
        1 => 10,
        2 => 30,
        _ => 60,
    })
}

/// The longest a VPN mode start that checks after going live takes to fail.
const LATE_CHECK: std::time::Duration = std::time::Duration::from_secs(15);

/// Said when the service can't be reached again after the link dropped while VPN mode was on.
const SERVICE_GONE: &str = "The VPN-mode service stopped";

/// How often a dropped service link is tried again, and how long VPN mode stays on without an answer.
const LINK_RETRY: std::time::Duration = std::time::Duration::from_secs(2);
const LINK_GRACE: std::time::Duration = std::time::Duration::from_secs(30);
/// How long one Status question to the service may take while the link is being checked.
const LINK_ASK: std::time::Duration = std::time::Duration::from_secs(5);

/// The wait before a look at the service, and how long that look may take, given the time since the link dropped. A
/// service that crashed took the kill switch's block with it, so the first looks come quickly.
fn link_look(since: std::time::Duration) -> (std::time::Duration, std::time::Duration) {
    if since < LINK_RETRY { (std::time::Duration::from_millis(200), std::time::Duration::from_secs(1)) } else { (LINK_RETRY, LINK_ASK) }
}

/// What the engine learned while its link to the service was down.
#[derive(Debug, Clone, PartialEq)]
enum LinkCheck {
    /// The pipe can't be opened. `stopped`: Windows reports the service as stopped or not installed.
    NoService { stopped: bool },
    /// The service answered with its status.
    Status(vpn_svc::proto::Status),
}

#[derive(Debug, Clone, PartialEq)]
enum LinkLost {
    /// Ask again in a moment.
    Waiting,
    /// The service still runs the session, so VPN mode stays on.
    Kept,
    /// VPN mode is over. The status goes through the same path as one the service pushed.
    Gone(vpn_svc::proto::Status),
}

/// The next step after a dropped link. VPN mode never shows as on for longer than LINK_GRACE without the service
/// confirming it.
fn link_lost_transition(waited: std::time::Duration, check: &LinkCheck) -> LinkLost {
    let gone = |error: Option<&String>| LinkLost::Gone(vpn_svc::proto::Status { error: Some(error.cloned().unwrap_or_else(|| SERVICE_GONE.into())), ..Default::default() });
    match check {
        LinkCheck::Status(s) if s.running => LinkLost::Kept,
        // A service that restarted has no session.
        LinkCheck::Status(s) if s.phase == vpn_svc::proto::Phase::Idle => gone(s.error.as_ref()),
        LinkCheck::NoService { stopped: true } => gone(None),
        _ if waited < LINK_GRACE => LinkLost::Waiting,
        _ => gone(None),
    }
}

/// Whether Windows reports the service as stopped or not installed.
async fn service_stopped() -> bool {
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    return tokio::task::spawn_blocking(vpn_svc::scm::query).await.is_ok_and(|s| matches!(s, vpn_svc::scm::SvcState::Stopped { .. } | vpn_svc::scm::SvcState::NotInstalled));
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    false
}

/// Failure causes the app explains in the user's language with a next step, each with the markers that show it. The
/// first match wins, so the more specific markers come first. A quick check's error wraps the reason it failed, so its
/// own marker comes last.
const CAUSES: &[(&str, &[&str])] = &[
    ("cancelled", &[vpn_svc::proto::CANCELLED]),
    ("kill_switch_other_vpn", &[vpn_svc::proto::KILL_SWITCH_CHAINED, vpn_svc::proto::KILL_SWITCH_OTHER_VPN]),
    ("kill_switch_failed", &[vpn_svc::proto::KILL_SWITCH_FAILED]),
    ("kill_switch_old_service", &[KILL_SWITCH_OLD_SERVICE]),
    ("fragment_old_service", &[FRAGMENT_OLD_SERVICE]),
    ("finalmask_old_service", &[FINALMASK_OLD_SERVICE, DECOY_OLD_SERVICE]),
    ("proxy_old_service", &[PROXY_OLD_SERVICE]),
    ("masque_old_service", &[MASQUE_OLD_SERVICE]),
    ("no_ipv6", &[vpn_core::netenv::NO_IPV6]),
    ("warp_no_server", &["to reach WARP through"]),
    ("insecure_link", &["turns certificate checks off (insecure=1)"]),
    ("ovpn_auth_refused", &[vpn_svc::proto::OVPN_AUTH_REFUSED]),
    ("ovpn_refused_why", &[vpn_svc::proto::OVPN_REFUSED_WHY]),
    ("ovpn_needs_code", &[vpn_svc::proto::OVPN_NEEDS_CODE]),
    ("ovpn_turned_away", &[vpn_svc::proto::OVPN_TURNED_AWAY]),
    ("server_silent", &[vpn_svc::proto::OVPN_NO_ANSWER]),
    ("ovpn_routes_missing", &[vpn_svc::proto::OVPN_ROUTES_MISSING]),
    ("ovpn_no_traffic", &[vpn_svc::proto::OVPN_NO_TRAFFIC]),
    ("ovpn_needs_auth", &["needs a username and password"]),
    ("ovpn_password", &["saved password can't be read"]),
    ("ovpn_config", &["OpenVPN config isn't allowed", "This OpenVPN config can't be used"]),
    ("firewall_blocked", &[vpn_svc::proto::FIREWALL_BLOCKED]),
    ("port_taken", &["address already in use", "only one usage", "local port is already taken", "because another app (process"]),
    ("entry_gone", &["Its entry server was removed"]),
    ("other_vpn", &["Another VPN ("]),
    ("service_stopped", &[SERVICE_GONE, "VPN-mode service closed the connection"]),
    ("service_missing", &["TunRay service", "needs TunRay installed"]),
    ("core_missing", &["No pinned Xray core", "doesn't match the pinned", "failed its integrity check", "OpenVPN isn't installed", "wintun.dll", "Xray core folder is missing"]),
    ("server_dns", &[vpn_svc::proto::SERVER_DNS_FAILED, vpn_core::tester::LOOKUPS_FAILED]),
    ("adapter_traffic", &[vpn_svc::proto::ADAPTER_TRAFFIC_FAILED]),
    ("tunnel_dns", &["DNS lookups through the VPN adapter failed"]),
    ("lookup_failed", &[vpn_svc::proto::SERVER_LOOKUP_FAILED]),
    ("routes_elsewhere", &["so VPN mode would not carry", concat!(vpn_core::os_name!(), " couldn't look up the route")]),
    ("adapter_restart", &[vpn_svc::proto::ADAPTER_NEEDS_RESTART]),
    ("adapter_down", &["VPN adapter did not come up", "VPN adapter couldn't be created", "adapter is already up in another process", "No free private subnet"]),
    // The supervisor's "Xray stopped 4 times in 60 s", and the engine's own notice for it.
    ("core_crashed", &[" times in ", "the engine kept stopping"]),
    ("core_failed", &["did not open port", "Xray stopped while starting", "Xray rejected the config", "OpenVPN couldn't be started"]),
    ("ovpn_stopped", &["OpenVPN stopped", "OpenVPN exited before connecting", "OpenVPN didn't finish connecting"]),
    ("quick_check_failed", &[vpn_svc::proto::QUICK_CHECK_FAILED]),
];

/// Whether a VPN-mode start failed in a way another connected VPN's firewall, kill switch or routes can cause: the
/// adapter didn't come up or carry traffic, Windows sent traffic past it, or Xray stopped while setting it up. A server
/// that didn't answer, or a refusal from it, isn't blamed on the other VPN.
fn other_vpn_may_block(error: &str) -> bool {
    match cause_of(error) {
        // A tunnel that passes nothing is the server's fault on its own, but another VPN's routes or filters can do it too.
        Some("adapter_down" | "adapter_traffic" | "routes_elsewhere" | "tunnel_dns" | "ovpn_routes_missing" | "ovpn_no_traffic") => true,
        Some("core_failed") => {
            let l = error.to_ascii_lowercase();
            l.contains("adapter") || l.contains("wintun")
        }
        _ => false,
    }
}

#[derive(Default)]
struct NetworkLook {
    /// The other VPNs and proxies in the way aren't the same as before.
    conflicts_changed: bool,
    /// Which network this PC is on.
    signature: String,
    /// The other VPNs that want all traffic, or None when that can't be read.
    full_vpns: Option<Vec<vpn_core::full_vpn::FullVpn>>,
}

/// The name the user knows a connected VPN by, when one other than TunRay's is connected.
async fn other_vpn_label() -> Option<String> {
    tokio::task::spawn_blocking(|| {
        let adapters = vpn_core::netenv::adapters().ok()?;
        let name = vpn_core::netenv::other_vpn(&adapters)?;
        Some(adapters.iter().find(|a| a.name == name).map(vpn_core::netenv::vpn_label).unwrap_or(name))
    })
    .await
    .ok()
    .flatten()
}

/// A failure's cause as a code for the app, from the engine's or the service's error text. None when the text says
/// nothing the app can explain better than the text itself.
fn cause_of(error: &str) -> Option<&'static str> {
    let l = error.to_ascii_lowercase();
    CAUSES.iter().find(|(_, markers)| markers.iter().any(|m| l.contains(&m.to_ascii_lowercase()))).map(|(code, _)| *code)
}

/// A connect's check pays for the tunnel and TLS handshakes, so it reads several times slower than the test's delay.
/// It only fills in a server that has no delay yet, and an OpenVPN server keeps its own kind of ping.
fn record_connected(e: &mut Results, ms: u32, openvpn: bool) {
    match (&e.real, openvpn) {
        (Some(LastResult::Reachable { .. }), true) | (Some(LastResult::Ok { .. }), false) => {}
        (_, true) => e.real = Some(LastResult::Reachable { ms }),
        (_, false) => e.real = Some(LastResult::Ok { ms }),
    }
    e.tested_at = Some(now_ms());
}

/// The delay shown for the live server everywhere: its test's, as in the server list, or the connect's check when the
/// last test didn't pass.
fn shown_ms(results: &HashMap<String, Results>, id: &str, checked: u32) -> u32 {
    match results.get(id).and_then(|r| r.real.as_ref()) {
        Some(LastResult::Ok { ms } | LastResult::Reachable { ms }) => *ms,
        _ => checked,
    }
}

/// Each server's last test for picking a stand-in: Some(ms) passed, with a delay that counts how reliable it was, None
/// failed, missing for the rest.
fn last_tests(results: &HashMap<String, Results>) -> HashMap<String, Option<u32>> {
    results
        .iter()
        .filter_map(|(id, r)| match &r.real {
            Some(LastResult::Ok { .. }) => Some((id.clone(), r.cost())),
            Some(LastResult::Failed { .. }) => Some((id.clone(), None)),
            _ => None,
        })
        .collect()
}

/// How long a passed test lets a connect go live before its check.
const FRESH_RESULT_MS: u64 = 30 * 60 * 1000;

/// A recent passed test. An OpenVPN server's test only shows it answers, which counts too: its start still proves the
/// sign-in and the tunnel, and only the traffic check moves to right after it goes live.
fn fresh_ms(r: &Results, now: u64, openvpn: bool) -> Option<u32> {
    let ms = match &r.real {
        Some(LastResult::Ok { ms }) => *ms,
        Some(LastResult::Reachable { ms }) if openvpn => *ms,
        _ => return None,
    };
    r.tested_at.filter(|at| now.saturating_sub(*at) < FRESH_RESULT_MS).map(|_| ms)
}

/// The VPN-mode server to start again after a switch away from it failed, unless it was the one that failed.
fn back_to(before: Option<&Profile>, failed: &Profile) -> Option<(String, String)> {
    before.filter(|p| p.id != failed.id).map(|p| (p.id.clone(), p.name.clone()))
}

/// Waits, up to `limit`, until the local ports of a core that just stopped can be taken again.
async fn ports_free(local: &LocalInbound, limit: std::time::Duration) {
    let addr = if local.allow_lan { std::net::Ipv4Addr::UNSPECIFIED } else { std::net::Ipv4Addr::LOCALHOST };
    let ports: Vec<u16> = [Some(local.socks_port), Some(local.http_port), local.system_port].into_iter().flatten().collect();
    let t0 = std::time::Instant::now();
    while t0.elapsed() < limit && !ports.iter().all(|p| std::net::TcpListener::bind((addr, *p)).is_ok()) {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
}

/// An app's connection to a local port, from Xray's access log: where it asked to go and through which inbound.
struct LocalFlow {
    host: String,
    port: u16,
    inbound: String,
    at: u64,
}

const MAX_FLOWS: usize = 4096;

/// What the router knows about a proxy-mode connection. SOCKS and the Windows proxy port sniff the site name from
/// the first bytes, so a request made to an IP may still match site rules. The HTTP port doesn't sniff.
fn flow_of<'a>(host: &'a str, port: u16, inbound: &'a str) -> vpn_core::xray::reroute::Flow<'a> {
    use vpn_core::xray::reroute::{Fact, Flow};
    let ip = host.parse::<std::net::IpAddr>().ok();
    Flow {
        inbound: Some(inbound),
        domain: match ip {
            None => Fact::Is(host),
            Some(_) if inbound == "in-http" => Fact::Absent,
            Some(_) => Fact::Unknown,
        },
        ip: ip.map(Fact::Is).unwrap_or(Fact::Absent),
        port: Some(port),
        process: Fact::Unknown,
    }
}

/// The server a session left in the service runs on, by its name. Names can repeat, so the last server used wins.
fn left_server(profiles: &[Profile], last: Option<&str>, name: &str) -> Option<String> {
    let same: Vec<&Profile> = profiles.iter().filter(|p| p.name == name).collect();
    same.iter().find(|p| Some(p.id.as_str()) == last).or(same.first()).map(|p| p.id.clone())
}

/// The app's address in Xray's access log: "... from 127.0.0.1:50001 accepted tcp:example.com:443 [...]".
fn access_source(line: &str) -> Option<std::net::SocketAddr> {
    let before = line.split(" accepted ").next()?;
    let (_, src) = before.rsplit_once("from ")?;
    let src = src.trim();
    let src = src.strip_prefix("tcp:").or_else(|| src.strip_prefix("udp:")).unwrap_or(src);
    src.parse().ok()
}
const MAX_LOGS: usize = 2000;
const PROFILES: &str = "profiles.json";
const RESULTS: &str = "results.json";
const SETTINGS: &str = "settings.json";
const SUBSCRIPTIONS: &str = "subscriptions.json";
const GROUPS: &str = "groups.json";
const LOCAL_AUTH: &str = "local-auth.json";
const DEVICE_SECRET: &str = "device-id.json";
const MAX_HOSTS: usize = 1000;
const MAX_HEALTH: usize = 60;
const BLOCK_CONFIRM: std::time::Duration = std::time::Duration::from_millis(1500);
const HEALTH_EVERY: std::time::Duration = std::time::Duration::from_secs(30);

/// Most servers of the live one's group, and of other groups, one failover round tests when it stops answering.
const FAILOVER_RACERS: usize = 64;

/// What a check of a live server that seemed stuck found.
enum Failover {
    /// Another check or connect is running, or the connection changed meanwhile.
    Busy,
    Healthy,
    /// Moved to another server, or started the live one afresh.
    Moved,
    /// Nothing answered.
    Down,
}

/// Reads Xray's access log line: "... from 127.0.0.1:5000 accepted tcp:example.com:443 [in-system >> proxy]".
fn parse_access(line: &str) -> Option<(String, String, u16, String, String)> {
    let rest = line.split(" accepted ").nth(1)?;
    let (dest, rest) = rest.split_once(' ')?;
    // HTTP proxy lines read "//host:port", SOCKS and TUN lines read "tcp:host:port".
    let (network, hostport) = match dest.strip_prefix("//") {
        Some(hp) => ("tcp", hp),
        None => dest.split_once(':')?,
    };
    let (host, port) = hostport.rsplit_once(':')?;
    let route = rest.split('[').nth(1)?.split(']').next()?;
    let (inbound, outbound) = route.split_once(" >> ").or_else(|| route.split_once(" -> "))?;
    Some((network.into(), host.trim_matches(['[', ']']).to_lowercase(), port.parse().ok()?, inbound.trim().into(), outbound.trim().into()))
}

/// Reads Xray's DNS log line: "... tcp:8.8.8.8:53 got answer: example.com. -> [192.0.2.1, 192.0.2.2] 40ms".
fn parse_dns(line: &str) -> Option<(String, Vec<std::net::IpAddr>)> {
    let (_, rest) = ["got answer: ", "cache HIT: ", "cache OPTIMISTE: "].iter().find_map(|m| line.split_once(m))?;
    let (name, rest) = rest.split_once(" -> [")?;
    let ips = rest.split(']').next()?.split(',').filter_map(|ip| ip.trim().parse().ok()).collect();
    Some((name.trim_end_matches('.').to_lowercase(), ips))
}

/// Most addresses whose names are remembered for the Activity list.
const MAX_NAMES: usize = 4096;

/// Xray logs this for every connection an app rule checks when Windows won't say which app opened it, such as one of
/// a protected system process ("Access is denied"). The reason is in Windows' language, so only the start is matched.
/// It was "Unables to find" before Xray 26.12.31.
fn process_unknown(line: &str) -> bool {
    line.contains("to find local process name")
}

/// One such line per ten minutes is kept. The rest would bury the log.
const PROCESS_UNKNOWN_EVERY_MS: u64 = 10 * 60 * 1000;

/// Whether a line that repeats is kept now, given when one was last kept. Records the time when it is.
fn keep_repeated(last: &mut Option<u64>, now: u64, every: u64) -> bool {
    if last.is_some_and(|t| now.saturating_sub(t) < every) {
        return false;
    }
    *last = Some(now);
    true
}

/// What Xray's DNS over TCP resolver logs when one lookup fails, lower case.
const TCP_RESOLVER_FAILURES: &[&str] =
    &["failed to dial namesever", "failed to send query", "failed to read response length", "failed to parse response length", "failed to parse dns over tcp response"];

fn log_level(line: &str) -> &'static str {
    let l = line.to_ascii_lowercase();
    // VPN mode asks its resolvers at once, so one failing isn't an error. A lookup that fails on all of them is
    // logged without a server URL and still counts. The DNS over TCP resolver's own failures name no server either,
    // and come from that one resolver only.
    if l.contains("app/dns: failed to retrieve response") && l.contains("> post \"") {
        return "debug";
    }
    if l.contains("app/dns: ") && TCP_RESOLVER_FAILURES.iter().any(|m| l.contains(m)) {
        return "debug";
    }
    if l.contains("[error]") || l.contains("failed") {
        "error"
    } else if l.contains("[warning]") {
        "warning"
    } else if l.contains("[debug]") {
        "debug"
    } else {
        "info"
    }
}

impl Inner {
    /// `p` as a core gets it: dialled the way a test found working on this network, if it needed one, then behind its
    /// entry server.
    fn ready(&self, p: &Profile) -> Profile {
        let step = self.results.get(&p.id).and_then(|r| r.split);
        // A link that changed since, say one that now brings its own splits, no longer takes the kept step.
        let p = match step.filter(|s| self.steps(p, &shaping(&self.settings)).contains(s)) {
            Some(step) => self.by(step, p),
            None => self.with_entry(p),
        };
        vpn_core::dns_route::server::with_resolvers(&p, &self.resolvers)
    }

    /// On Windows, VPN mode's kill switch lets only the service and the cores out, so this process's decoy relay can't
    /// reach a server. On Linux it lets TunRay's group out, which the engine is in, and on macOS the relay is the service's.
    fn decoy_barred(&self) -> bool {
        cfg!(windows) && self.vpn.is_some() && self.settings.kill_switch
    }

    /// The failed servers a removal takes. `after_test` is the same as for `remove_failed_where`.
    fn removable<'a>(&'a self, after_test: Option<&'a std::collections::HashSet<String>>) -> impl Iterator<Item = &'a Profile> {
        let live = self.session.as_ref().map(|s| &s.profile.id).or_else(|| self.vpn.as_ref().map(|(p, _)| &p.id));
        self.profiles.iter().filter(move |p| {
            Some(&p.id) != live
                && after_test.is_none_or(|ids| ids.contains(&p.id))
                // An entry server stays: removing it would change where those servers go.
                && !self.is_entry(&p.id)
                && match self.results.get(&p.id).and_then(|r| r.real.as_ref()) {
                    Some(LastResult::Failed { reason }) => after_test.is_none() || cause_of(reason) != Some("server_dns"),
                    _ => false,
                }
        })
    }

    /// The servers to test a second time before they are removed, with the ones that passed. A router that loses its
    /// internet for a few seconds fails every server tested meanwhile, and this computer can't see that.
    fn start_recheck(&mut self) -> Option<(Vec<Profile>, Vec<String>)> {
        let t = self.testing.as_ref().filter(|t| self.settings.remove_failed_after_test && t.background.is_none() && !t.net_lost && !t.passed.is_empty())?;
        let again: Vec<Profile> = self.removable(Some(&t.failed)).filter(|p| !t.rechecked.contains(&p.id)).cloned().collect();
        let t = self.testing.as_mut().filter(|_| !again.is_empty())?;
        for p in &again {
            // Only a second failure that is saved counts.
            t.failed.remove(&p.id);
            t.waiting.insert(p.id.clone());
            t.rechecked.insert(p.id.clone());
        }
        t.total += again.len();
        Some((again, t.passed.clone()))
    }
}

/// Decoys on macOS need root, so the engine dials through the service's relay. An older service has none to give.
#[cfg(target_os = "macos")]
async fn borrow_relay(link: Option<&crate::vpnsvc::SvcLink>) {
    let relay = match link {
        Some(l) => tokio::time::timeout(LINK_ASK, l.call(vpn_svc::proto::Request::DecoyRelay)).await.ok().and_then(Result::ok),
        None => None,
    };
    vpn_core::decoy::set_relay(relay.and_then(|v| serde_json::from_value(v).ok()).flatten());
}

mod app_update;
mod comeback;
mod crashes;
mod entries;
#[cfg(test)]
mod entries_test;
mod exit;
#[cfg(test)]
mod failover_test;
mod fallback;
mod give_way;
mod groups;
mod home;
mod learning;
mod net_results;
mod over_dns;
mod patience;
#[cfg(test)]
mod speed_of_tests;
mod switching;
mod takeover;
mod udp;
mod warp_country;
mod warp_ip;
mod warp_scout;
mod warp_setup;
mod ways;
#[cfg(test)]
mod ways_test;

struct Inner {
    /// When servers behind a DNS tunnel last got their turn.
    dns_tried: Option<std::time::Instant>,
    /// The resolvers of the network this PC is on, for servers behind a DNS tunnel.
    resolvers: Vec<std::net::IpAddr>,
    /// What points at a network that drops all UDP.
    udp: udp::Udp,
    /// A server picked while another connect was running. The latest pick wins.
    queued: Option<String>,
    /// The queued server goes again even if it's the live one (a mode switch made during a connect).
    queued_reopen: bool,
    profiles: Vec<Profile>,
    results: HashMap<String, Results>,
    session: Option<Session>,
    phase: ConnPhase,
    target: Option<String>,
    since: Option<u64>,
    switching_from: Option<String>,
    want_system_proxy: bool,
    testing: Option<Testing>,
    conflicts: Vec<ConflictView>,
    settings: Settings,
    /// Set when the last connect attempt kept the old session because the new one failed.
    recover_failed_open: bool,
    subs: Vec<Subscription>,
    /// Groups made by hand. They stay when they are empty.
    groups: Vec<String>,
    /// The same as `Daemon::countries`, for building a server's way out.
    known_countries: Arc<std::sync::Mutex<switching::Countries>>,
    updating: std::collections::HashSet<String>,
    /// Subscriptions whose provider had no servers to give at the last try.
    waiting_subs: std::collections::HashSet<String>,
    creds: Credentials,
    /// The Windows proxy port, picked once per run so it stays put across switches.
    system_port: Option<u16>,
    vpn: Option<(Profile, u32)>,
    /// The server to go back to if a quick VPN-mode start fails its check.
    vpn_prev: Option<String>,
    vpn_service: &'static str,
    /// Ports used instead of the ones in Settings because another app held them: (asked, used).
    port_fallback: Option<((u16, u16), (u16, u16))>,
}

/// One background loop that starts VPN mode again.
#[derive(Default)]
struct VpnRetry {
    end: CancellationToken,
    /// Its own start is running, or being watched for a moment after it went live.
    trying: std::sync::atomic::AtomicBool,
}

pub struct Daemon {
    inner: Mutex<Inner>,
    device_secret: std::sync::OnceLock<String>,
    /// Saves still on their way to the disk, for the engine to wait for before it ends.
    queued_saves: std::sync::Mutex<Vec<tokio::task::JoinHandle<()>>>,
    /// When the user turned VPN mode on, until a start has used it.
    takeover: std::sync::Mutex<Option<std::time::Instant>>,
    /// Woken on every state change, so a queued pick starts as soon as the current connect ends.
    queue_kick: tokio::sync::Notify,
    /// Rules changed while a connect ran, so they go into the new connection once it's up.
    routing_kick: tokio::sync::Notify,
    /// One rules update at a time, so an older set can't land after a newer one.
    routing_lock: Mutex<()>,
    /// VPN mode was picked at this start, over the mode used last.
    moved_to_vpn: std::sync::atomic::AtomicBool,
    /// Bumped by every connect and disconnect, so an overtaken connect throws its result away instead of reconnecting.
    conn_gen: std::sync::atomic::AtomicU64,
    /// How often the user disconnected, so a recovery that was still running neither connects again nor says that the
    /// server is down.
    stops: std::sync::atomic::AtomicU64,
    /// Ends the connect that's running when the user cancels it, instead of letting it finish and then undoing it.
    connecting: std::sync::Mutex<CancellationToken>,
    /// True while a connect runs, so a test running at the same time holds new probes back.
    hold_tests: tokio::sync::watch::Sender<bool>,
    /// The running clean Cloudflare address scan, one at a time.
    clean_scan: std::sync::Mutex<Option<CancellationToken>>,
    pub events: broadcast::Sender<Event>,
    data: PathBuf,
    cores: CoreStore,
    sysproxy: SystemProxy,
    pub shutdown: CancellationToken,
    // Plain mutexes: these are touched from sync code (notices) and never held across an await.
    logs: std::sync::Mutex<std::collections::VecDeque<LogLine>>,
    /// The names behind the addresses apps connect to, from Xray's own DNS.
    names: std::sync::Mutex<HashMap<std::net::IpAddr, String>>,
    activity: std::sync::Mutex<(HashMap<String, ActivityEntry>, std::collections::HashSet<String>)>,
    /// Proxy-mode connections by the app's local port, so a rule change resets only the ones it moves.
    flows: std::sync::Mutex<HashMap<u16, LocalFlow>>,
    /// When Xray last logged that it couldn't find the app behind a connection, see `keep_repeated`.
    process_unknown_at: std::sync::Mutex<Option<u64>>,
    health: std::sync::Mutex<std::collections::VecDeque<HealthPoint>>,
    recovering: std::sync::atomic::AtomicBool,
    bypass_dirty: std::sync::atomic::AtomicBool,
    warned: std::sync::Mutex<std::collections::HashSet<String>>,
    store: crate::store::Store,
    svc: Mutex<Option<Arc<crate::vpnsvc::SvcLink>>>,
    /// Set while a dropped service link is being checked, so a second drop doesn't start another check.
    link_watch: std::sync::atomic::AtomicBool,
    /// The service's kill switch blocks traffic outside the tunnel and no session carries it, as its last status said.
    blocked: std::sync::atomic::AtomicBool,
    /// Another VPN wants all traffic while the kill switch is on. The service starts nothing beside it, so a server that
    /// doesn't answer is left alone until that VPN is off.
    held_up: std::sync::atomic::AtomicBool,
    /// The step the service's start has reached, as its last status said.
    start_stage: std::sync::Mutex<Option<StartStage>>,
    /// What trying the ways past filters found for the last connect that needed them.
    past: std::sync::Mutex<ways::Past>,
    /// The tries to connect again after Xray kept stopping.
    crashes: std::sync::Mutex<crashes::Crashes>,
    patience: std::sync::Mutex<patience::Patience>,
    /// What the next engine has to know if this one crashes.
    was_on: std::sync::Mutex<comeback::WasOn>,
    /// The connect generation TunRay stopped trying at, plus one.
    gave_up_at: std::sync::atomic::AtomicU64,
    /// The loop starting VPN mode again in the background, so only one does it.
    vpn_retry: std::sync::Mutex<Option<Arc<VpnRetry>>>,
    /// VPN mode ran with the kill switch since the user last connected from off. Only then does a failed start under
    /// the block get retried in the background. A Disconnect clears it, under the state lock, so a retry that checks
    /// it can't start VPN mode again after the user disconnected.
    live_under_block: std::sync::atomic::AtomicBool,
    /// The same for VPN mode without the kill switch. Set once VPN mode passed all its checks, so a connect that never
    /// worked isn't tried over and over.
    keep_vpn: std::sync::atomic::AtomicBool,
    /// The running direct test. Kept in memory only, so it's off after every start.
    direct: std::sync::Mutex<Option<DirectTestView>>,
    /// Failed test results not saved during this test run, because the kill switch blocked the test's traffic.
    unsaved_failures: std::sync::atomic::AtomicUsize,
    /// How many of those need a decoy, which the kill switch doesn't let out in VPN mode.
    unsaved_decoys: std::sync::atomic::AtomicUsize,
    /// When a running test last found no network, in ms.
    offline_at: std::sync::atomic::AtomicU64,
    /// When a running test last asked, in ms, and whether the network was gone.
    line: std::sync::Mutex<(u64, bool)>,
    #[cfg(test)]
    unplugged: std::sync::atomic::AtomicBool,
    /// A speed test of the live connection is running.
    speed_current: std::sync::atomic::AtomicBool,
    /// App connections that asked for `Event::Traffic`. The counters are read only while this is above zero.
    traffic_watchers: std::sync::atomic::AtomicUsize,
    /// A read of the traffic counters is running, so a slow one doesn't pile up.
    traffic_busy: std::sync::atomic::AtomicBool,
    /// Speeds and totals since connecting, and the last totals for the snapshot.
    traffic: std::sync::Mutex<(vpn_core::xray::stats::Meter, Option<TrafficTotals>)>,
    /// The service version the current service link answered Hello with, so traffic isn't asked of an older one.
    svc_version: std::sync::Mutex<Option<(std::sync::Weak<crate::vpnsvc::SvcLink>, u32)>>,
    /// When a connection last went live on a server, in Unix ms. A background move waits 10 minutes after it.
    last_switch: std::sync::atomic::AtomicU64,
    /// The generation of the last connect to a server TunRay chose itself.
    auto_pick: std::sync::atomic::AtomicU64,
    /// When the last background retest started, in Unix ms.
    retest_last: std::sync::atomic::AtomicU64,
    /// A server that just answered a race, with its time, so the switch to it needn't check it again.
    proven: std::sync::Mutex<Option<(String, u32, std::time::Instant)>>,
    /// The next switch to the live server itself resets its connections, as after it got stuck.
    heal: std::sync::atomic::AtomicBool,
    /// When the live server was last started afresh after it got stuck.
    healed_at: std::sync::Mutex<Option<std::time::Instant>>,
    /// The next connect starts the core afresh instead of changing the running one.
    fresh_start: std::sync::atomic::AtomicBool,
    /// Server addresses looked up while the connection worked, for a switch when lookups through it can't.
    addrs: std::sync::Mutex<HashMap<String, std::net::IpAddr>>,
    addrs_at: std::sync::Mutex<Option<std::time::Instant>>,
    /// Watches the live traffic for a server that stopped answering.
    stall: std::sync::Mutex<crate::resilience::Stall>,
    ticks: std::sync::atomic::AtomicU64,
    /// Health checks missed in a row.
    misses: std::sync::atomic::AtomicU32,
    /// Counts the time in VPN mode without an answer from any server.
    silent: std::sync::Mutex<Option<tokio_util::sync::CancellationToken>>,
    /// Stand-ins that didn't answer since the live server stopped, so the next round tries others.
    tried: std::sync::Mutex<std::collections::HashSet<String>>,
    /// The group a recovery left, to go back to when it answers again.
    home: std::sync::Mutex<home::Home>,
    /// The countries of servers and of the user, for the switching rules.
    countries: Arc<std::sync::Mutex<switching::Countries>>,
    /// The server TunRay moved to or picked on its own. Any other live server is the user's pick.
    auto: std::sync::Mutex<Option<switching::Auto>>,
    /// When to read the user's own country next. None is now.
    home_due: std::sync::Mutex<Option<std::time::Instant>>,
    /// When a server TunRay picked was last left for its country.
    left_at: std::sync::Mutex<Option<std::time::Instant>>,
    /// Servers that work but that the switching rules kept the last recovery from.
    left_out: std::sync::atomic::AtomicUsize,
    logfile: crate::diagnostics::LogFile,
    /// The automatic WARP setup and what ends it. Kept after it ends, so the window can still show the result.
    warp_scan: std::sync::Mutex<Option<(vpn_ipc::WarpScanView, CancellationToken)>>,
    /// WARP's last few IP addresses, newest last. Held while a new one is being looked for.
    warp_ips: Mutex<std::collections::VecDeque<String>>,
    exit: std::sync::Mutex<Option<exit::Seen>>,
    /// What worked with WARP on each network, and the key of the one this PC is on.
    scout: std::sync::Mutex<crate::scout::Memory>,
    net_key: std::sync::Mutex<Option<String>>,
    /// How often the network changed, and the change `net_key` is up to date with.
    net_moves: std::sync::atomic::AtomicU64,
    net_known: std::sync::atomic::AtomicU64,
    /// `net_moves` when VPN mode last went live.
    vpn_moves: std::sync::atomic::AtomicU64,
    /// Held while finding out which network this is.
    learning: Mutex<()>,
    /// Test results of the networks the PC isn't on.
    net_results: std::sync::Mutex<net_results::NetResults>,
    /// Made once per install, so a network's key can't be worked back to its router's address without it.
    net_salt: String,
    /// A scan started because every server stopped answering runs, so recovery waits for what it finds.
    rescuing: std::sync::atomic::AtomicBool,
    /// The scout's own check of the WARP server is running.
    scout_checking: std::sync::atomic::AtomicBool,
}

fn to_last(o: &Outcome) -> Option<LastResult> {
    match o {
        Outcome::Ok { ms } => Some(LastResult::Ok { ms: *ms }),
        Outcome::Reachable { ms } => Some(LastResult::Reachable { ms: *ms }),
        Outcome::Failed { reason } => Some(LastResult::Failed { reason: reason.clone() }),
        Outcome::Unsupported { reason } => Some(LastResult::Unsupported { reason: reason.clone() }),
        Outcome::Cancelled => None,
    }
}

/// Whether another app holds a local port. The Windows proxy always points at 127.0.0.1, and another app there
/// would get the traffic even while Xray listens on 0.0.0.0 for the LAN, so loopback is always checked.
fn port_taken(lan: bool, port: u16) -> bool {
    let busy = |addr: std::net::Ipv4Addr| std::net::TcpListener::bind((addr, port)).is_err();
    busy(std::net::Ipv4Addr::LOCALHOST) || (lan && busy(std::net::Ipv4Addr::UNSPECIFIED))
}

/// The Windows proxy port. It stays the same while the live session holds it, so a switch doesn't touch the Windows
/// setting. Otherwise it is checked again, since another app may have taken it since TunRay last used it.
fn system_port_for(current: Option<u16>, recheck: bool, taken: impl Fn(u16) -> bool) -> Option<u16> {
    match current {
        Some(p) if !recheck || !taken(p) => Some(p),
        _ => vpn_core::xray::process::free_ports(1).ok().map(|p| p[0]),
    }
}

/// Adds the subscriptions an app import brought and returns how many are new. One TunRay already has keeps its name,
/// and a name another subscription uses gets a number. The import's servers follow the name.
fn add_subs(subs: &mut Vec<Subscription>, report: &mut ImportReport) -> usize {
    let mut names: HashMap<String, String> = HashMap::new();
    let mut new = 0;
    for (name, url) in &report.subscriptions {
        let kept = match subs.iter().find(|s| s.url == *url) {
            Some(s) => s.name.clone(),
            None => {
                let kept = vpn_core::apps::free_name(name, |n| subs.iter().any(|s| s.name == n) || (n != name && report.subscriptions.iter().any(|(other, _)| other == n)));
                subs.push(Subscription::new(format!("s{:x}{new}", now_ms()), kept.clone(), url.clone()));
                new += 1;
                kept
            }
        };
        names.insert(name.clone(), kept);
    }
    for p in &mut report.profiles {
        if let Some(name) = names.get(&p.group) {
            p.group = name.clone();
        }
    }
    new
}

/// What each split did for the servers it was tried on, mildest first. No split means as they are.
type LadderRuns = Vec<(Option<vpn_core::antifilter::Step>, Vec<tester::TestResult>)>;

/// What a second try goes through.
#[derive(Clone, Copy, PartialEq)]
enum Tries {
    AsIsAndSteps,
    /// They just failed as they are.
    Steps,
    /// Their own address doesn't answer.
    Decoy,
}

/// How a round of tests runs.
struct Way<'a> {
    opts: &'a TestOptions,
    bin: &'a Result<PathBuf>,
    cancel: &'a CancellationToken,
    around: bool,
    /// Tries servers as they are first, without what helped them before.
    fresh: bool,
    /// Tries the steps past a filter on servers that failed.
    ladder: bool,
    /// Whether a port that opens or not says something about its server. In VPN mode, under the kill switch and beside
    /// another VPN, this process reaches servers another way than the test's Xray does.
    knocks: bool,
}

/// Servers that passed a test, asked again while the ones that failed get their second try. One Xray stays up for it,
/// since starting one for each check leaves gaps on a busy PC that a short outage fits into.
struct Passed {
    watch: Option<tester::Watch>,
    /// Asked only when no other server passed.
    ovpn: Vec<Profile>,
    opts: TestOptions,
}

impl Passed {
    /// Whether one of them answers within `limit`.
    async fn answer(&self, limit: std::time::Duration) -> bool {
        if let Some(w) = &self.watch {
            return w.answers(&self.opts.probe_url, limit).await;
        }
        let mut any = false;
        let opts = TestOptions { timeout: limit, ..self.opts.clone() };
        tester::reach_openvpn_all(&self.ovpn, &opts, &CancellationToken::new(), |r| any |= matches!(r.outcome, Outcome::Ok { .. })).await;
        any
    }

    /// False once none of them answers before `over`: the internet can go a second time and be back before the test ends.
    async fn keeps_answering(&self, over: &CancellationToken) -> bool {
        while !over.is_cancelled() {
            if !self.answer(self.opts.timeout).await {
                return false;
            }
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {}
                _ = over.cancelled() => {}
            }
        }
        true
    }
}

impl Daemon {
    pub fn new(data: PathBuf, cores: CoreStore) -> Arc<Self> {
        let store = crate::store::Store::new(data.clone());
        let used_before = [SETTINGS, PROFILES, SUBSCRIPTIONS, RESULTS, crate::scout::SALT_FILE].iter().any(|f| data.join(f).exists());
        let mut unreadable = Vec::new();
        let mut profiles: Vec<Profile> = store.load(PROFILES, &mut unreadable).unwrap_or_default();
        // Clean names saved before import did it. The id doesn't depend on the name.
        for p in &mut profiles {
            let clean = vpn_core::parse::clean_name(&p.name);
            if !clean.is_empty() {
                p.name = clean;
            }
            // The pin in a Hysteria2 link was not read before.
            vpn_core::certpin::adopt_hysteria_pin(p);
        }
        let results = store.load(RESULTS, &mut unreadable).unwrap_or_default();
        let saved: Option<Settings> = store.load(SETTINGS, &mut unreadable);
        let has_settings = saved.is_some();
        let mut settings = saved.unwrap_or_default();
        settings.routing.refresh_presets();
        settings.upgrade();
        // Only a new install opens in VPN mode. Saved at once, since the next start isn't the first any more.
        if used_before {
            if !has_settings {
                settings.open_in_vpn = false;
            }
        } else {
            let _ = store.save(SETTINGS, &serde_json::to_vec(&settings).unwrap_or_default());
        }
        let moved_to_vpn = settings.open_in_vpn && !settings.vpn_mode;
        settings.vpn_mode |= settings.open_in_vpn;
        settings.fit_platform();
        let mut subs: Vec<Subscription> = store.load(SUBSCRIPTIONS, &mut unreadable).unwrap_or_default();
        subs::split_same_names(&mut subs);
        let groups = store.load(GROUPS, &mut unreadable).unwrap_or_default();
        let scout = store.load(crate::scout::FILE, &mut unreadable).unwrap_or_default();
        let countries: switching::Countries = store.load(switching::FILE, &mut unreadable).unwrap_or_default();
        let countries = Arc::new(std::sync::Mutex::new(countries.with_zone()));
        let net_results = store.load(net_results::FILE, &mut unreadable).unwrap_or_default();
        let net_salt = store.load::<String>(crate::scout::SALT_FILE, &mut unreadable).unwrap_or_else(|| {
            let s = vpn_core::netenv::new_salt();
            let _ = store.save(crate::scout::SALT_FILE, &serde_json::to_vec(&s).unwrap_or_default());
            s
        });
        // The local-port password stays the same across runs, so copied proxy URLs keep working.
        let creds = store.load::<(String, String)>(LOCAL_AUTH, &mut unreadable).map(|(user, pass)| Credentials { user, pass }).unwrap_or_else(|| {
            let c = Credentials::random();
            // Refused while the file is held, so a password the user may still need stays on disk.
            let _ = store.save(LOCAL_AUTH, &serde_json::to_vec(&(&c.user, &c.pass)).unwrap_or_default());
            c
        });
        let logfile = crate::diagnostics::LogFile::open(&data);
        let (events, _) = broadcast::channel(1024);
        let daemon = Arc::new(Self {
            device_secret: Default::default(),
            queued_saves: Default::default(),
            takeover: Default::default(),
            warp_scan: Default::default(),
            warp_ips: Default::default(),
            exit: Default::default(),
            scout: std::sync::Mutex::new(scout),
            net_key: Default::default(),
            net_moves: Default::default(),
            net_known: Default::default(),
            vpn_moves: Default::default(),
            learning: Default::default(),
            net_results: std::sync::Mutex::new(net_results),
            net_salt,
            rescuing: Default::default(),
            scout_checking: Default::default(),
            queue_kick: tokio::sync::Notify::new(),
            routing_kick: tokio::sync::Notify::new(),
            routing_lock: Mutex::new(()),
            conn_gen: std::sync::atomic::AtomicU64::new(0),
            connecting: std::sync::Mutex::new(CancellationToken::new()),
            hold_tests: tokio::sync::watch::channel(false).0,
            clean_scan: std::sync::Mutex::new(None),
            inner: Mutex::new(Inner {
                udp: udp::Udp::default(),
                dns_tried: None,
                resolvers: Vec::new(),
                queued: None,
                queued_reopen: false,
                profiles,
                results,
                session: None,
                phase: ConnPhase::Off,
                target: None,
                since: None,
                switching_from: None,
                want_system_proxy: settings.system_proxy,
                testing: None,
                conflicts: Vec::new(),
                settings,
                recover_failed_open: false,
                subs,
                groups,
                known_countries: countries.clone(),
                updating: Default::default(),
                waiting_subs: Default::default(),
                creds,
                system_port: None,
                vpn: None,
                vpn_prev: None,
                vpn_service: if cfg!(target_os = "android") { "missing" } else { "unknown" },
                port_fallback: None,
            }),
            events,
            sysproxy: proxy_with_sign_in_restore(SystemProxy::new(data.join("sysproxy.journal.json"))),
            data,
            cores,
            shutdown: CancellationToken::new(),
            logs: Default::default(),
            names: Default::default(),
            activity: Default::default(),
            flows: Default::default(),
            process_unknown_at: Default::default(),
            health: Default::default(),
            recovering: Default::default(),
            bypass_dirty: Default::default(),
            warned: Default::default(),
            store,
            svc: Mutex::new(None),
            link_watch: Default::default(),
            blocked: Default::default(),
            held_up: Default::default(),
            start_stage: Default::default(),
            stops: Default::default(),
            crashes: Default::default(),
            patience: Default::default(),
            was_on: Default::default(),
            gave_up_at: Default::default(),
            past: Default::default(),
            vpn_retry: Default::default(),
            live_under_block: Default::default(),
            keep_vpn: Default::default(),
            direct: Default::default(),
            unsaved_failures: Default::default(),
            unsaved_decoys: Default::default(),
            offline_at: Default::default(),
            line: Default::default(),
            #[cfg(test)]
            unplugged: Default::default(),
            speed_current: Default::default(),
            traffic_watchers: Default::default(),
            traffic_busy: Default::default(),
            traffic: Default::default(),
            svc_version: Default::default(),
            moved_to_vpn: moved_to_vpn.into(),
            last_switch: Default::default(),
            auto_pick: Default::default(),
            retest_last: Default::default(),
            proven: Default::default(),
            heal: Default::default(),
            healed_at: Default::default(),
            fresh_start: Default::default(),
            addrs: Default::default(),
            addrs_at: Default::default(),
            stall: Default::default(),
            ticks: Default::default(),
            misses: Default::default(),
            silent: Default::default(),
            tried: Default::default(),
            home: Default::default(),
            countries,
            auto: Default::default(),
            home_due: Default::default(),
            left_at: Default::default(),
            left_out: Default::default(),
            logfile,
        });
        for note in unreadable {
            daemon.push_log("warning", "app", note);
        }
        daemon
    }

    pub fn recover(&self) -> Option<String> {
        #[cfg(target_os = "macos")]
        vpn_core::macproc::end_orphans(self.cores.root());
        #[cfg(windows)]
        {
            let journal = vpn_core::journal::Journal::new(self.data.join("vpn.journal.json"));
            if !journal.pending().is_empty() {
                match journal.restore(&vpn_core::journal::WindowsOps) {
                    Ok(done) if !done.is_empty() => tracing::info!("restored {} network settings after an unexpected stop", done.len()),
                    Ok(_) => {}
                    Err(e) => tracing::warn!("could not restore network settings: {e:#}"),
                }
            }
        }
        match self.sysproxy.restore() {
            Ok(true) => Some(format!("Restored your {} settings after an unexpected stop", vpn_core::SYSTEM_PROXY)),
            Ok(false) => None,
            Err(e) => Some(format!("Could not restore your {} settings: {e:#}", vpn_core::SYSTEM_PROXY)),
        }
    }

    fn push_log(&self, level: &str, source: &str, line: String) {
        let entry = LogLine { at: now_ms(), level: level.into(), source: source.into(), line };
        self.logfile.write(entry.at, level, source, &entry.line);
        if let Ok(mut logs) = self.logs.lock() {
            if logs.len() >= MAX_LOGS {
                logs.pop_front();
            }
            logs.push_back(entry.clone());
        }
        let _ = self.events.send(Event::Log { entry });
    }

    /// While recovering on its own this only logs, unless `always` is set.
    /// Returns the task checking the network directly, when one runs.
    fn failure(self: &Arc<Self>, kind: &'static str, server: String, kept: Option<String>, title: String, detail: String, always: bool) -> Option<tokio::task::JoinHandle<crate::diagnose::Diagnosis>> {
        if !always && self.recovering.load(std::sync::atomic::Ordering::SeqCst) {
            self.push_log("warning", "app", format!("{title}: {detail}"));
            return None;
        }
        let cause = cause_of(&detail).map(str::to_string);
        let past = if matches!(kind, "connect_failed" | "switch_failed" | "vpn_failed") { self.past() } else { Default::default() };
        let tried_ways = past.tried;
        let amount = (kind == "server_down").then(|| self.left_out.load(std::sync::atomic::Ordering::SeqCst) as u64).filter(|n| *n > 0);
        // While the kill switch blocks traffic, a direct check of the network can only fail, and would blame the network.
        // A link with insecure=1 fails on the certificate whatever the network does, and a server whose lookups failed
        // has already answered.
        if local_failure(&detail) || matches!(cause.as_deref(), Some("insecure_link" | "server_dns")) || self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            self.push_log("error", "app", format!("{title}: {detail}"));
            let _ = self.events.send(Event::Notice {
                level: "error".into(),
                title,
                detail: Some(detail),
                kind: Some(kind.into()),
                server: Some(server),
                kept,
                diagnosis: None,
                amount,
                cause,
                other_vpn: None,
                tried_ways,
            });
            return None;
        }
        let (me, stops) = (self.clone(), self.stops());
        Some(tokio::spawn(async move {
            let probe = me.inner.lock().await.settings.probe_url.clone();
            let d = crate::diagnose::run(&probe).await.with_heard(past.heard.is_some());
            // The user has disconnected since, so it's no longer news.
            if me.stops() != stops {
                return d;
            }
            me.push_log("error", "app", format!("{title}: {detail} (direct check: {})", d.code()));
            let _ = me.events.send(Event::Notice {
                level: "error".into(),
                title,
                detail: Some(detail),
                kind: Some(kind.into()),
                server: Some(server),
                kept,
                diagnosis: Some(d.code().into()),
                amount,
                cause,
                other_vpn: None,
                tried_ways,
            });
            d
        }))
    }

    /// A failure that another connected VPN may have caused. It names that VPN, and no check of the network runs, since
    /// it would go through that VPN and say nothing about the server.
    #[allow(clippy::too_many_arguments)]
    fn other_vpn_failure(&self, kind: &str, server: String, kept: Option<String>, title: String, detail: String, vpn: &str, always: bool) {
        self.push_log("error", "app", format!("{vpn} is connected and may be what stopped VPN mode. Disconnect it or turn off its firewall or kill switch, or use App ports or Whole PC."));
        // A recovery's tries only go to the log, as in failure(), or a retry loop would repeat this notice.
        if !always && self.recovering.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let _ = self.events.send(Event::Notice {
            level: "error".into(),
            title,
            detail: Some(detail),
            kind: Some(kind.into()),
            server: Some(server),
            kept,
            diagnosis: None,
            amount: None,
            cause: Some("other_vpn".into()),
            other_vpn: Some(vpn.to_string()),
            tried_ways: false,
        });
    }

    fn notice(&self, level: &str, title: impl Into<String>, detail: Option<String>) {
        self.notice_full(level, title, detail, None, None, None);
    }

    /// A notice with a failure kind, the server it names and a cause code, for the app to explain.
    fn notice_full(&self, level: &str, title: impl Into<String>, detail: Option<String>, kind: Option<&str>, server: Option<String>, cause: Option<&str>) {
        let title = title.into();
        let lvl = match level {
            "error" => "error",
            "warning" | "warn" => "warning",
            _ => "info",
        };
        self.push_log(
            lvl,
            "app",
            match &detail {
                Some(d) => format!("{title}: {d}"),
                None => title.clone(),
            },
        );
        let _ = self.events.send(Event::Notice {
            level: level.into(),
            title,
            detail,
            kind: kind.map(str::to_string),
            server,
            kept: None,
            diagnosis: None,
            amount: None,
            cause: cause.map(str::to_string),
            other_vpn: None,
            tried_ways: false,
        });
    }

    fn persist(&self, inner: &Inner) {
        self.persist_in(inner, &[PROFILES, RESULTS, SETTINGS, SUBSCRIPTIONS]);
        let ids: std::collections::HashSet<&str> = inner.profiles.iter().map(|p| p.id.as_str()).collect();
        let mut nr = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
        if nr.prune(&ids) {
            self.save_net_results(&nr);
        }
    }

    fn bytes_of(inner: &Inner, name: &str) -> Option<Vec<u8>> {
        match name {
            PROFILES => serde_json::to_vec_pretty(&inner.profiles),
            RESULTS => serde_json::to_vec(&inner.results),
            SETTINGS => serde_json::to_vec_pretty(&Settings { system_proxy: inner.want_system_proxy, ..inner.settings.clone() }),
            SUBSCRIPTIONS => serde_json::to_vec_pretty(&inner.subs),
            GROUPS => serde_json::to_vec(&inner.groups),
            _ => return None,
        }
        .ok()
    }

    /// Saves what a connect changes without holding it up: a write waits for the disk, which can take hundreds of
    /// milliseconds, and the window would learn about the connection only after it.
    fn persist_later(self: &Arc<Self>, inner: &Inner, names: &[&'static str]) {
        let ticket = self.store.ticket();
        let files: Vec<_> = names.iter().filter_map(|&n| Some((n, Self::bytes_of(inner, n)?))).collect();
        let me = self.clone();
        let save = tokio::task::spawn_blocking(move || {
            for (name, bytes) in files {
                if let Err(e) = me.store.save_as(name, &bytes, ticket) {
                    me.save_failed(name, e);
                }
            }
        });
        let mut queued = self.queued_saves.lock().unwrap_or_else(|e| e.into_inner());
        queued.retain(|s| !s.is_finished());
        queued.push(save);
    }

    /// Saves the files in this order and returns the ones that weren't saved.
    fn persist_in(&self, inner: &Inner, order: &[&'static str]) -> Vec<&'static str> {
        let mut failed = Vec::new();
        let ticket = self.store.ticket();
        for &name in order {
            let Some(bytes) = Self::bytes_of(inner, name) else { continue };
            if let Err(e) = self.store.save_as(name, &bytes, ticket) {
                self.save_failed(name, e);
                failed.push(name);
            }
        }
        failed
    }

    /// One notice per held file, and one per kind of write error, so a failing disk doesn't flood the window.
    fn save_failed(&self, name: &str, e: crate::store::SaveError) {
        use crate::store::SaveError;
        let key = match &e {
            SaveError::Held(_) => format!("save:held:{name}"),
            SaveError::Io(err) => format!("save:io:{:?}", err.kind()),
        };
        if !self.warned.lock().map(|mut w| w.insert(key)).unwrap_or(false) {
            tracing::warn!("{name} not saved: {e:?}");
            return;
        }
        match e {
            SaveError::Held(h) => {
                let title = match name {
                    PROFILES => "Your server list wasn't saved",
                    SETTINGS => "Your settings weren't saved",
                    SUBSCRIPTIONS => "Your subscriptions weren't saved",
                    _ => "Your test results weren't saved",
                };
                let kept = match &h.copy {
                    Some(c) => format!(" A copy is in {}.", c.display()),
                    None => String::new(),
                };
                self.notice(
                    "warning",
                    title,
                    Some(format!("{}{kept} TunRay left the file as it is, so changes you make now last only until TunRay closes. Fix or remove the file, then restart TunRay.", h.reason)),
                );
            }
            SaveError::Io(err) => {
                self.notice("warning", "TunRay couldn't save your changes", Some(format!("Writing {name} in {} failed ({err}). The last saved version is still there.", self.data.display())))
            }
        }
    }

    fn core_view(&self) -> CoreView {
        match self.cores.active_binary() {
            Ok((v, _)) => CoreView { version: v, verified: true, error: None },
            Err(e) => CoreView { version: self.cores.state().map(|s| s.active).unwrap_or_default(), verified: false, error: Some(format!("{e:#}")) },
        }
    }

    fn snapshot_of(&self, inner: &Inner) -> Snapshot {
        let live = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|v| &v.0));
        let judge = self.judge(inner, live);
        let servers = inner
            .profiles
            .iter()
            .map(|p| {
                let r = inner.results.get(&p.id).cloned().unwrap_or_default();
                ServerView {
                    id: p.id.clone(),
                    name: p.name.clone(),
                    group: if p.group.is_empty() { "Imported".into() } else { p.group.clone() },
                    protocol: p.protocol.name().into(),
                    transport: if vpn_core::dns_route::server::asked(p) { "DNS" } else { p.transport.name() }.into(),
                    security: p.security.name().into(),
                    port: p.port,
                    ping: r.ping,
                    real: r.real,
                    tested_at: r.tested_at,
                    via_vpn: r.via_vpn,
                    vpn_only: matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }),
                    needs_auth: matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { needs_auth: true, .. }),
                    has_auth: matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { auth: Some(_), .. }),
                    speed: r.speed,
                    speed_at: r.speed_at,
                    split: r.split.filter(|s| inner.settings.try_splits && *s != vpn_core::antifilter::Step::Entry).map(|s| s.code().into()),
                    hops_ports: vpn_core::antifilter::hops_ports(p),
                    can_pin: vpn_core::certpin::can_pin(p),
                    pinned: vpn_core::certpin::user_pinned(p),
                    cdn: vpn_core::cfscan::fronted(p).is_some() && vpn_core::chain::entry_of(&inner.with_entry(p)).is_none(),
                    warp: vpn_core::warp::Options::of(p).map(|o| vpn_ipc::WarpView {
                        http2: o.http2,
                        sni: o.sni,
                        ipv6: o.ipv6,
                        opener: o.opener,
                        stun: o.stun,
                        decoy: o.decoy,
                        wireguard: o.wireguard,
                        second: o.second,
                        port: o.port,
                        address: o.address,
                        through: inner.warp_country().and_then(|_| vpn_core::chain::entry_of(&inner.with_entry(p))).filter(|e| !vpn_core::chain::is_dead_end(e)).map(|e| e.name),
                    }),
                    country: judge.read(p),
                    steady: r.steady,
                    address: vpn_core::warp::Options::of(p).is_none().then(|| p.address.clone()),
                    by_hand: !judge.likely(p),
                    entry: inner.entry_view(p),
                    through_entry: inner.through_entry(p),
                }
            })
            .collect();
        let s = inner.session.as_ref();
        Snapshot {
            servers,
            conn: ConnView {
                phase: inner.phase.clone(),
                live_id: s.map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.clone())).or_else(|| inner.switching_from.clone()),
                target_id: inner.target.clone(),
                verified_ms: s.map(|s| (&s.profile.id, s.verified_ms)).or_else(|| inner.vpn.as_ref().map(|v| (&v.0.id, v.1))).map(|(id, ms)| shown_ms(&inner.results, id, ms)),
                since: inner.since,
                socks: s.map(|s| format!("127.0.0.1:{}", s.local.socks_port)),
                http: s.map(|s| format!("127.0.0.1:{}", s.local.http_port)),
                system_proxy: inner.want_system_proxy,
                auth: s.filter(|s| s.local.auth).map(|s| format!("{}:{}", s.local.creds.user, s.local.creds.pass)),
                vpn_mode: inner.settings.vpn_mode,
                vpn_service: inner.vpn_service.into(),
                blocked: self.blocked.load(std::sync::atomic::Ordering::SeqCst),
                retrying: inner.phase != ConnPhase::On && (self.retrying() || self.retrying_after_crashes()),
                gave_up: self.gave_up(inner),
                traffic: self.traffic.lock().ok().and_then(|t| t.1),
                exit: (inner.phase == ConnPhase::On).then(|| self.exit_view(s.map(|s| s.profile.id.as_str()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.as_str())))).flatten(),
                stage: (inner.phase == ConnPhase::Connecting).then(|| *self.start_stage.lock().unwrap_or_else(|e| e.into_inner())).flatten(),
                direct_test: self.direct_view(inner),
            },
            warp_scan: self.warp_scan_view(),
            scout: self.scout_view(),
            home_country: self.home_country(inner),
            best: self.first_pick(inner, &judge),
            no_udp: inner.udp_gone(),
            only_udp: inner.udp_gone() && inner.profiles.iter().all(|p| udp::needs_udp(&inner.ready(p))),
            warp_country: inner.warp_country().map(String::from),
            testing: inner.testing.as_ref().map(|t| TestingView {
                kind: t.kind.clone(),
                done: t.done,
                total: t.total,
                started_at: t.started_at,
                background: t.background.is_some(),
                groups: t.by_group(&inner.profiles),
            }),
            groups: inner.groups.clone(),
            core: self.core_view(),
            conflicts: inner.conflicts.clone(),
            health: self.health.lock().map(|h| h.iter().cloned().collect()).unwrap_or_default(),
            routing_mode: match inner.settings.routing.mode {
                vpn_core::routing::Mode::Rules => "rules".into(),
                vpn_core::routing::Mode::Global => "global".into(),
            },
            rule_count: inner.settings.routing.count(),
            subs: inner
                .subs
                .iter()
                .map(|s| SubView {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    url: s.url.clone(),
                    updated_at: s.updated_at,
                    error: s.error.clone(),
                    auto: s.auto,
                    count: inner.profiles.iter().filter(|p| p.group == s.name).count(),
                    updating: inner.updating.contains(&s.id),
                    user_agent: s.user_agent.clone(),
                    filter: s.filter.clone(),
                    entry: s.entry.clone(),
                    device_id: s.device_id,
                    info: (s.meta != vpn_core::parse::SubMeta::default()).then(|| SubInfo {
                        upload: s.meta.upload,
                        download: s.meta.download,
                        total: s.meta.total,
                        expire: s.meta.expire,
                        title: s.meta.title.clone(),
                        update_hours: s.meta.update_hours,
                        support_url: s.meta.support_url.clone(),
                        web_page_url: s.meta.web_page_url.clone(),
                    }),
                })
                .collect(),
        }
    }

    /// Read-only, about 15 ms. True when the list changed.
    pub async fn refresh_conflicts(&self) -> bool {
        self.look_at_network().await.conflicts_changed
    }

    async fn look_at_network(&self) -> NetworkLook {
        let ours = self.sysproxy.is_ours();
        let (found, signature, full_vpns) = tokio::task::spawn_blocking(move || {
            let adapters = vpn_core::netenv::adapters().ok();
            #[cfg(target_os = "android")]
            let signature = vpn_core::android::signature();
            #[cfg(not(target_os = "android"))]
            let signature = adapters.as_deref().map(crate::resilience::network_signature).unwrap_or_default();
            let full_vpns = adapters.as_deref().and_then(vpn_core::full_vpn::now);
            (vpn_core::netenv::scan_with(&adapters.unwrap_or_default(), ours), signature, full_vpns)
        })
        .await
        .unwrap_or_default();
        let views = found
            .into_iter()
            .map(|c| ConflictView { kind: serde_json::to_value(c.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(), name: c.name, detail: c.detail, blocks_tun: c.blocks_tun })
            .collect::<Vec<_>>();
        let mut inner = self.inner.lock().await;
        let changed = inner.conflicts != views;
        inner.conflicts = views;
        NetworkLook { conflicts_changed: changed, signature, full_vpns }
    }

    pub async fn is_idle(&self) -> bool {
        let inner = self.inner.lock().await;
        !self.warp_scan_running()
            && inner.phase == ConnPhase::Off
            && inner.vpn.is_none()
            && inner.testing.is_none()
            && inner.updating.is_empty()
            && !self.speed_current.load(std::sync::atomic::Ordering::SeqCst)
            && !(self.vpn_retry().is_some() && self.owes_vpn(&inner))
            && !self.retrying_after_crashes()
            // The block would end with the engine.
            && !(self.gave_up(&inner) && self.blocked.load(std::sync::atomic::Ordering::SeqCst))
    }

    pub async fn snapshot(&self) -> Snapshot {
        let inner = self.inner.lock().await;
        self.snapshot_of(&inner)
    }

    pub(crate) async fn broadcast_state(&self) {
        // TunRay may move to the server under test by itself, or disconnect, which ends the test in the service too.
        let ended = {
            let inner = self.inner.lock().await;
            let live = inner.vpn.as_ref().map(|v| &v.0);
            let mut d = self.direct.lock().unwrap_or_else(|e| e.into_inner());
            // Another server of the list can have the same address.
            let same = |id: &str, live: &Profile| live.id == id || inner.profiles.iter().any(|p| p.id == id && p.address.eq_ignore_ascii_case(&live.address));
            let over = d.as_ref().is_some_and(|d| inner.phase == ConnPhase::Off || live.is_some_and(|l| same(&d.id, l)));
            over && d.take().is_some()
        };
        if ended && let Some(link) = self.svc.lock().await.clone().filter(|l| l.alive()) {
            tokio::spawn(async move { link.call(vpn_svc::proto::Request::DirectTest { addresses: Vec::new(), secs: 0 }).await });
        }
        let snap = self.snapshot().await;
        let connecting = snap.conn.phase == ConnPhase::Connecting;
        self.hold_tests.send_if_modified(|h| std::mem::replace(h, connecting) != connecting);
        let _ = self.events.send(Event::State { snapshot: Box::new(snap) });
        self.queue_kick.notify_one();
    }

    pub async fn import(self: &Arc<Self>, source: ImportSource, group: Option<String>) -> Result<ImportSummary> {
        let report: ImportReport = match source {
            ImportSource::Text { text } => import_text(&text),
            ImportSource::File { name, base64, siblings } => {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD.decode(base64.trim()).context("The file couldn't be read")?;
                if bytes.len() > 4 * 1024 * 1024 {
                    bail!("The file is too large to be a server list");
                }
                let lower = name.to_ascii_lowercase();
                let stem = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().to_string());
                if lower.ends_with(".ovpn") || lower.ends_with(".conf") {
                    let files = sibling_files(&siblings)?;
                    vpn_core::parse::import_ovpn_with(&String::from_utf8_lossy(&bytes), stem.as_deref(), &files)
                } else {
                    import_text(&String::from_utf8_lossy(&bytes))
                }
            }
            ImportSource::Url { url, device_id, name } => {
                let url = url.trim().to_string();
                let id = {
                    let mut inner = self.inner.lock().await;
                    match inner.subs.iter_mut().find(|s| s.url == url) {
                        Some(s) => {
                            s.device_id |= device_id;
                            s.id.clone()
                        }
                        None => {
                            let name = match name.map(|n| vpn_core::parse::clean_name(&n)).filter(|n| !n.is_empty()) {
                                Some(n) => vpn_core::apps::free_name(&n, |n| inner.subs.iter().any(|s| s.name == n) || inner.made_group(n)),
                                None => vpn_core::apps::free_name(&subs::name_for(&url, &inner.subs), |n| inner.subs.iter().any(|s| s.name == n) || inner.made_group(n)),
                            };
                            let id = format!("s{:x}", now_ms());
                            inner.subs.push(Subscription { device_id, ..Subscription::new(id.clone(), name, url.clone()) });
                            id
                        }
                    }
                };
                let u = self.update_sub(&id).await;
                if let Some(e) = u.error {
                    let mut inner = self.inner.lock().await;
                    // The address works and the provider has no servers at the moment, so it's kept and tried again.
                    if inner.waiting_subs.contains(&id) {
                        return Ok(ImportSummary { added: 0, duplicates: 0, skipped: Vec::new(), ids: Vec::new(), group: Some(u.name), subscriptions: 0, notes: Vec::new(), waiting: Some(e) });
                    }
                    // A subscription that never downloaded isn't worth keeping, unless the first download is still running.
                    if e != "Already updating" && inner.subs.iter().any(|s| s.id == id && s.updated_at.is_none()) {
                        inner.subs.retain(|s| s.id != id);
                        self.persist(&inner);
                    }
                    drop(inner);
                    self.broadcast_state().await;
                    bail!("{e}");
                }
                let (ids, name) = {
                    let inner = self.inner.lock().await;
                    // The provider's title may have renamed the subscription on this first download.
                    let name = inner.subs.iter().find(|s| s.id == id).map_or(u.name.clone(), |s| s.name.clone());
                    (inner.profiles.iter().filter(|p| p.group == name).map(|p| p.id.clone()).collect(), name)
                };
                return Ok(ImportSummary { added: u.added, duplicates: u.total - u.added, skipped: Vec::new(), ids, group: Some(name), subscriptions: 0, notes: Vec::new(), waiting: None });
            }
            ImportSource::App { app, path } => import_app(app, path).await?,
            ImportSource::V2rayn { path } => import_app("v2rayn".into(), path).await?,
        };
        let mut report = report;
        for n in &report.notes {
            self.push_log("info", "app", format!("Import left out {n}"));
        }
        for p in &mut report.profiles {
            if let vpn_core::model::Protocol::OpenVpn { auth, .. } = &mut p.protocol
                && let Some(a) = auth
                && !vpn_core::secret::is_protected(&a.password)
            {
                match vpn_core::secret::protect(&a.password) {
                    Ok(p) => a.password = p,
                    Err(_) => *auth = None,
                }
            }
        }
        let mut inner = self.inner.lock().await;
        let into = group.map(|g| inner.group_for(&g)).transpose()?;
        let new_subs = add_subs(&mut inner.subs, &mut report);
        if let Some(g) = &into {
            let subs = &inner.subs;
            report.profiles.iter_mut().filter(|p| !subs.iter().any(|s| s.name == p.group)).for_each(|p| p.group = g.clone());
        }
        let mut added = 0;
        let ids: Vec<String> = report.profiles.iter().map(|p| p.id.clone()).collect();
        let mut counts: HashMap<String, usize> = HashMap::new();
        for p in &report.profiles {
            *counts.entry(p.group.clone()).or_default() += 1;
        }
        for p in report.profiles {
            if let Some(existing) = inner.profiles.iter_mut().find(|x| x.id == p.id) {
                existing.name = p.name;
                if !p.group.is_empty() {
                    existing.group = p.group;
                }
            } else {
                inner.profiles.push(p);
                added += 1;
            }
        }
        self.persist(&inner);
        if into.is_some() {
            self.persist_in(&inner, &[GROUPS]);
        }
        // An address pasted among links brings no servers of its own yet.
        let fresh: Vec<String> =
            inner.subs.iter().filter(|s| s.updated_at.is_none() && report.subscriptions.iter().any(|(_, u)| *u == s.url) && !counts.contains_key(&s.name)).map(|s| s.id.clone()).collect();
        drop(inner);
        self.broadcast_state().await;
        if !fresh.is_empty() {
            let me = self.clone();
            tokio::spawn(async move { me.update_subs(Some(fresh)).await });
        }
        let group = counts.into_iter().max_by_key(|(_, n)| *n).map(|(g, _)| g).filter(|g| !g.is_empty());
        Ok(ImportSummary {
            added,
            duplicates: report.duplicates,
            skipped: report.skipped.iter().map(|s| if s.scheme == "openvpn" { s.reason.clone() } else { format!("Line {}: {}", s.line, s.reason) }).collect(),
            ids,
            group,
            subscriptions: new_subs,
            notes: report.notes,
            waiting: None,
        })
    }

    pub async fn set_server_auth(self: &Arc<Self>, id: String, username: String, password: String) -> Result<()> {
        let username = username.trim().to_string();
        if username.is_empty() || username.len() > 512 || password.len() > 512 {
            bail!("Enter a username and a password of up to 512 characters");
        }
        let protected = vpn_core::secret::protect(&password)?;
        let mut inner = self.inner.lock().await;
        let p = inner.profiles.iter_mut().find(|p| p.id == id).context("That server no longer exists")?;
        let vpn_core::model::Protocol::OpenVpn { auth, .. } = &mut p.protocol else { bail!("Only OpenVPN servers take a username and password") };
        *auth = Some(vpn_core::model::OvpnAuth { username, password: protected });
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn remove(self: &Arc<Self>, ids: Vec<String>) -> Result<()> {
        // In VPN mode the live server is held in `vpn`, not `session`.
        let live = {
            let inner = self.inner.lock().await;
            inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|(p, _)| p.id.clone()))
        };
        if live.as_ref().is_some_and(|l| ids.contains(l)) {
            self.disconnect().await?;
        }
        let mut inner = self.inner.lock().await;
        let names: HashMap<String, String> = inner.profiles.iter().filter(|p| ids.contains(&p.id)).map(|p| (p.id.clone(), p.name.clone())).collect();
        inner.profiles.retain(|p| !ids.contains(&p.id));
        inner.results.retain(|k, _| !ids.contains(k));
        let lost: Vec<_> = ids.iter().map(|id| (names.get(id).cloned(), inner.entry_moved(id, None))).collect();
        self.persist(&inner);
        drop(inner);
        for (name, l) in lost {
            self.tell_bereft(name, &l);
        }
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn remove_failed(self: &Arc<Self>) -> Result<usize> {
        self.remove_failed_where(None).await
    }

    /// `after_test` holds the servers that failed in the test that just ran, and limits the removal to them. Servers
    /// that failed only VPN mode's lookups stay then, since App ports and Whole PC may still work with them.
    async fn remove_failed_where(self: &Arc<Self>, after_test: Option<&std::collections::HashSet<String>>) -> Result<usize> {
        let ids: Vec<String> = {
            let inner = self.inner.lock().await;
            inner.removable(after_test).map(|p| p.id.clone()).collect()
        };
        let n = ids.len();
        if n > 0 {
            self.remove(ids).await?;
        }
        Ok(n)
    }

    pub async fn test(self: &Arc<Self>, ids: Option<Vec<String>>, kind: TestKind, concurrency: Option<usize>) -> Result<()> {
        self.settle_network().await;
        let (profiles, cancel) = {
            let mut inner = self.inner.lock().await;
            let profiles: Vec<Profile> = inner.profiles.iter().filter(|p| ids.as_ref().is_none_or(|ids| ids.contains(&p.id))).cloned().collect();
            if profiles.is_empty() {
                bail!("There are no servers to test");
            }
            // The user's own test goes first and at full speed: a background run is cancelled, and this one starts after it.
            if let Some(t) = inner.testing.as_mut().filter(|t| t.background.is_some()) {
                t.cancel.cancel();
            }
            let running = inner.testing.as_ref().map(|t| (&t.kind, t.cancel.is_cancelled()));
            // A speed test of the live connection shares the line, so a run of them waits for it.
            if kind == TestKind::Speed && self.speed_current.load(std::sync::atomic::Ordering::SeqCst) {
                bail!("A speed test is already running");
            }
            match test_join(running, &kind) {
                join @ (TestJoin::AfterCancelled | TestJoin::After | TestJoin::Pause) => {
                    if let Some(t) = inner.testing.as_mut() {
                        add_next(&mut t.next, NextTest { ids, kind, concurrency });
                        if join == TestJoin::Pause {
                            t.paused = true;
                            t.cancel.cancel();
                        }
                    }
                    return Ok(());
                }
                TestJoin::Join => {
                    if let Some(t) = inner.testing.as_mut() {
                        let fresh: Vec<Profile> = profiles.into_iter().filter(|p| t.waiting.insert(p.id.clone())).collect();
                        if !fresh.is_empty() {
                            t.planned.extend(fresh.iter().map(|p| p.id.clone()));
                            t.total += fresh.len();
                            t.queue.push((fresh, concurrency));
                            t.joined.notify_one();
                        }
                    }
                    drop(inner);
                    self.broadcast_state().await;
                    return Ok(());
                }
                TestJoin::Start => {
                    let t = Testing::new(kind.clone(), profiles.iter().map(|p| p.id.clone()), concurrency.unwrap_or(inner.settings.test_concurrency));
                    let cancel = t.cancel.clone();
                    inner.testing = Some(t);
                    (profiles, cancel)
                }
            }
        };
        self.broadcast_state().await;
        let me = self.clone();
        tokio::spawn(async move { me.run_tests(profiles, kind, concurrency, cancel).await });
        Ok(())
    }

    async fn run_tests(self: &Arc<Self>, mut profiles: Vec<Profile>, mut kind: TestKind, mut concurrency: Option<usize>, mut cancel: CancellationToken) {
        loop {
            let mut ok = 0usize;
            let mut failed = None;
            self.unsaved_failures.store(0, std::sync::atomic::Ordering::SeqCst);
            self.unsaved_decoys.store(0, std::sync::atomic::Ordering::SeqCst);
            let batch = |list: Vec<Profile>, concurrency: Option<usize>, cancel: CancellationToken| {
                let (me, kind) = (self.clone(), kind.clone());
                async move { if list.is_empty() { (0, None) } else { me.test_batch(&list, &kind, concurrency, &cancel).await } }
            };
            let began = now_ms();
            let line = self.watch_line();
            let (joined, first) = match self.inner.lock().await.testing.as_mut() {
                Some(t) => (t.joined.clone(), t.start_batch(&mut profiles, concurrency)),
                None => Default::default(),
            };
            // Each on its own task: a batch in line for the lock taken below has to go on by itself.
            let mut batches = tokio::task::JoinSet::new();
            batches.spawn(batch(profiles, concurrency, first));
            let mut inner = loop {
                tokio::select! {
                    Some(done) = batches.join_next() => {
                        let (n, err) = done.unwrap_or_else(|e| (0, Some(e.into())));
                        ok += n;
                        failed = failed.or(err);
                    }
                    _ = joined.notified() => {}
                }
                let mut inner = self.inner.lock().await;
                if let Some(t) = inner.testing.as_mut().filter(|_| !cancel.is_cancelled() && (kind != TestKind::Speed || batches.is_empty())) {
                    for (mut list, c) in std::mem::take(&mut t.queue) {
                        let stop = t.start_batch(&mut list, c);
                        batches.spawn(batch(list, c, stop));
                    }
                }
                if !batches.is_empty() {
                    continue;
                }
                let again = if kind == TestKind::Real && failed.is_none() && !cancel.is_cancelled() { inner.start_recheck() } else { None };
                // The lock is kept, so nothing can join a run that is about to end.
                let Some((again, passed)) = again else { break inner };
                drop(inner);
                let (me, cancel, again) = (self.clone(), cancel.clone(), batch(again, concurrency, cancel.clone()));
                batches.spawn(async move {
                    me.broadcast_state().await;
                    let watch = tokio::select! {
                        w = me.watch_passed(&passed) => w,
                        _ = cancel.cancelled() => return (0, None),
                    };
                    let (mut done, mut lost) = ((0, None), true);
                    if let Some(watch) = watch {
                        let over = CancellationToken::new();
                        let second = async {
                            let done = again.await;
                            over.cancel();
                            done
                        };
                        let kept_up = async {
                            tokio::select! {
                                up = watch.keeps_answering(&over) => up,
                                _ = cancel.cancelled() => true,
                            }
                        };
                        let up;
                        (done, up) = tokio::join!(second, kept_up);
                        lost = !up;
                    }
                    if !lost {
                        return done;
                    }
                    if let Some(t) = me.inner.lock().await.testing.as_mut() {
                        t.net_lost = true;
                    }
                    done
                });
            };
            let (total, next, background, failures, passed, net_lost, paused) = {
                let mut t = inner.testing.take().unwrap_or_else(|| Testing::new(kind.clone(), [], 1));
                if t.paused {
                    add_next(&mut t.next, NextTest { ids: Some(t.waiting.drain().collect()), kind: kind.clone(), concurrency: None });
                }
                let background = t.background.take().map(|live| (live, t.planned.into_iter().collect::<Vec<_>>()));
                let mut waiting = t.next.into_iter();
                let next = waiting.by_ref().find_map(|n| {
                    let ps: Vec<Profile> = inner.profiles.iter().filter(|p| n.ids.as_ref().is_none_or(|ids| ids.contains(&p.id))).cloned().collect();
                    (!ps.is_empty()).then_some((ps, n.kind, n.concurrency))
                });
                let next = next.map(|(ps, k, c)| {
                    let mut t = Testing::new(k.clone(), ps.iter().map(|p| p.id.clone()), c.unwrap_or(inner.settings.test_concurrency));
                    t.next = waiting.collect();
                    let token = t.cancel.clone();
                    inner.testing = Some(t);
                    ((ps, k, c), token)
                });
                self.persist_later(&inner, &[RESULTS]);
                t.failed.retain(|id| t.rechecked.contains(id));
                (t.total - t.rechecked.len(), next, background, t.failed, t.passed, t.net_lost, t.paused)
            };
            drop(inner);
            drop(line);
            let ran = failed.is_none();
            match failed {
                // Nobody asked for a background run, so its trouble goes to the log only.
                Some(e) if background.is_some() => self.push_log("warning", "app", format!("The background retest could not run: {e:#}")),
                Some(e) => self.notice("error", "The test could not run", Some(format!("{e:#}"))),
                None => {}
            }
            let unsaved = self.unsaved_failures.swap(0, std::sync::atomic::Ordering::SeqCst);
            if unsaved > 0 {
                let title = "Failed tests weren't saved".to_string();
                let decoys = self.unsaved_decoys.load(std::sync::atomic::Ordering::SeqCst) == unsaved;
                // The network may have gone just before the run, see `cut_short`.
                let tries = self.inner.lock().await.settings.test_timeout_secs * 2000;
                let offline = !decoys && !self.blocked.load(std::sync::atomic::Ordering::SeqCst) && self.offline_at.load(std::sync::atomic::Ordering::SeqCst) + tries >= began;
                let detail = if decoys {
                    format!("{unsaved} server(s) need a decoy, and the kill switch stops decoys in VPN mode, so this test can't tell whether they work.")
                } else {
                    let why = if offline { "The internet connection dropped" } else { "The kill switch blocked traffic" };
                    format!("{why} during the test, so {unsaved} failed result(s) may not mean those servers are down.")
                };
                self.push_log("warning", "app", format!("{title}: {detail}"));
                // Like its other trouble, a background run's goes to the log only.
                if background.is_none() {
                    let _ = self.events.send(Event::Notice {
                        level: "warning".into(),
                        title,
                        detail: Some(detail),
                        kind: Some("tests_blocked".into()),
                        server: None,
                        kept: None,
                        diagnosis: if decoys { Some("decoy".into()) } else { offline.then(|| "offline".into()) },
                        amount: Some(unsaved as _),
                        cause: None,
                        other_vpn: None,
                        tried_ways: false,
                    });
                }
            }
            let auto = self.inner.lock().await.settings.remove_failed_after_test;
            // Servers are never removed after a run the user didn't start.
            let removed = if !auto || !ran || cancel.is_cancelled() || background.is_some() || failures.is_empty() && !net_lost {
                0
            } else if !net_lost && self.still_answers(&passed).await {
                self.remove_failed_where(Some(&failures)).await.unwrap_or(0)
            } else {
                self.push_log("warning", "app", "Failed servers weren't removed: the servers that passed this test stopped answering too, so the internet may have dropped".to_string());
                0
            };
            // A paused run isn't over.
            if !paused {
                let _ = self.events.send(Event::TestFinished { kind: kind.clone(), ok, total, cancelled: cancel.is_cancelled(), removed, background: background.is_some() });
            }
            self.broadcast_state().await;
            if let Some((live, tested)) = background.filter(|_| ran && !cancel.is_cancelled()) {
                let me = self.clone();
                tokio::spawn(async move { me.move_if_faster(live, tested).await });
            }
            let Some(((ps, k, c), token)) = next else { break };
            (profiles, kind, concurrency, cancel) = (ps, k, c, token);
        }
    }

    /// The last few servers that passed in this run, OpenVPN ones apart, and how to ask them. `quick` picks the fastest
    /// ones and waits less, to notice an outage of a few seconds.
    async fn passed_servers(&self, passed: &[String], quick: bool) -> (Vec<Profile>, Vec<Profile>, TestOptions) {
        let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        let inner = self.inner.lock().await;
        let mut there: Vec<&Profile> = passed.iter().rev().filter_map(|id| inner.profiles.iter().find(|p| p.id == *id)).collect();
        let mut timeout = std::time::Duration::from_secs(inner.settings.test_timeout_secs);
        if quick {
            let delay = |p: &Profile| match inner.results.get(&p.id).and_then(|r| r.real.as_ref()) {
                Some(LastResult::Ok { ms }) => u64::from(*ms),
                _ => u64::MAX,
            };
            there.sort_by_key(|p| delay(p));
            // Each request also pays for the handshakes, so a slow server gets longer.
            let wait = there.first().map_or(0, |p| delay(p)).saturating_mul(5).max(3000);
            timeout = timeout.min(std::time::Duration::from_millis(wait));
        }
        let (ovpn, xray): (Vec<Profile>, Vec<Profile>) = there.into_iter().take(3).map(|p| inner.ready(p)).partition(|p| matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }));
        let opts = TestOptions { timeout, probe_url: inner.settings.probe_url.clone(), interface, shaping: shaping(&inner.settings), ..TestOptions::default() };
        (ovpn, xray, opts)
    }

    /// Whether one of the servers that passed in this run still answers. When a router loses its internet partway
    /// through, this computer still has a network, and working servers fail along with the dead ones.
    async fn still_answers(&self, passed: &[String]) -> bool {
        let (ovpn, xray, opts) = self.passed_servers(passed, false).await;
        let cancel = CancellationToken::new();
        let answered = std::sync::atomic::AtomicBool::new(false);
        let note = |r: &tester::TestResult| {
            if matches!(r.outcome, Outcome::Ok { .. }) {
                answered.store(true, std::sync::atomic::Ordering::SeqCst);
                cancel.cancel();
            }
        };
        let with_xray = async {
            if let (false, Ok((_, bin))) = (xray.is_empty(), self.cores.active_binary()) {
                let _ = tester::real_delay_all(&bin, &xray, &opts, &cancel, note).await;
            }
        };
        tokio::join!(with_xray, tester::reach_openvpn_all(&ovpn, &opts, &cancel, note));
        answered.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Readies the fastest servers that passed to be asked again and again. None when none of them answers now.
    async fn watch_passed(&self, passed: &[String]) -> Option<Passed> {
        let (ovpn, xray, opts) = self.passed_servers(passed, true).await;
        let full = std::time::Duration::from_secs(self.inner.lock().await.settings.test_timeout_secs);
        let mut now = Passed { watch: None, ovpn, opts };
        if let (false, Ok((_, bin))) = (xray.is_empty(), self.cores.active_binary()) {
            // Around another VPN first, then through it, as tests do.
            let around = now.opts.interface.clone();
            for iface in [around.as_deref(), None].into_iter().skip(usize::from(around.is_none())) {
                now.watch = tester::Watch::start(&bin, &xray, &now.opts, iface).await.ok().flatten();
                if now.watch.is_some() && now.answer(full).await {
                    return Some(now);
                }
            }
            now.watch = None;
        }
        now.answer(full).await.then_some(now)
    }

    async fn test_batch(self: &Arc<Self>, profiles: &[Profile], kind: &TestKind, concurrency: Option<usize>, cancel: &CancellationToken) -> (usize, Option<anyhow::Error>) {
        if *kind == TestKind::Speed {
            return self.speed_batch(profiles, concurrency, cancel).await;
        }
        let (test_cfg, fresh, turns) = {
            let inner = self.inner.lock().await;
            // A test the user starts tries each server as it is first: a kept way in may no longer be needed. The kept
            // one is replaced only by what this test finds, so a cancelled test leaves it.
            let fresh = *kind == TestKind::Real && inner.testing.as_ref().is_some_and(|t| t.background.is_none());
            (
                (
                    inner.settings.test_concurrency,
                    inner.settings.test_timeout_secs,
                    inner.settings.probe_url.clone(),
                    shaping(&inner.settings),
                    inner.settings.vpn_mode,
                    inner.settings.check_flow,
                    inner.settings.try_splits || profiles.iter().any(|p| vpn_core::chain::own(p).is_some()),
                    self.country_url(&inner),
                ),
                fresh,
                inner.testing.as_ref().map(|t| t.turns.clone()),
            )
        };
        let bin = self.cores.active_binary().map(|(_, b)| b);
        // With another VPN on, test from the real adapter, so results hold once that VPN is off.
        let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        if let Some(name) = &interface {
            self.push_log("info", "app", format!("Another VPN is on, so servers are tested through {name} directly"));
        }
        let around = interface.is_some();
        let opts = TestOptions {
            concurrency: concurrency.unwrap_or(test_cfg.0),
            timeout: std::time::Duration::from_secs(test_cfg.1),
            probe_url: test_cfg.2,
            interface,
            hold: Some(self.hold_tests.subscribe()),
            shaping: test_cfg.3,
            // VPN mode looks names up through the server, which App ports and Whole PC leave to the server itself.
            lookups: test_cfg.4,
            flow: test_cfg.5.then(tester::FlowCheck::default),
            country: test_cfg.7,
            eager: false,
            shared: turns,
            heard: None,
        };
        let in_vpn = self.in_vpn().await;
        let knocks = !around && !in_vpn && !self.blocked.load(std::sync::atomic::Ordering::SeqCst);
        let way = Way { opts: &opts, bin: &bin, cancel, around, fresh, ladder: test_cfg.6, knocks };
        if *kind == TestKind::Real && cfg!(target_os = "android") && profiles.len() > 1 {
            return self.test_in_waves(profiles, &way).await;
        }
        // A background run stays calm, so it doesn't get in the way of what the user does.
        if *kind == TestKind::Real && fresh {
            return self.test_reachable(profiles, &way).await;
        }
        self.test_twice(profiles, kind, &way).await
    }

    /// Tests servers, and the ones that failed once more in a calmer round.
    async fn test_twice(self: &Arc<Self>, profiles: &[Profile], kind: &TestKind, way: &Way<'_>) -> (usize, Option<anyhow::Error>) {
        let Way { opts, bin, cancel, around, fresh, ladder, .. } = *way;
        let (mut ok, retry, _, failed) = self.test_pass(profiles, kind, opts, bin, cancel, around, |_| true, fresh).await;
        if retry.is_empty() {
            return (ok, failed);
        }
        // A server can miss one round for reasons that aren't its own: a burst of parallel handshakes, a connect or
        // VPN-mode switch changing routes and DNS mid-test. It's only shown as failed if a calmer second try fails too.
        let again: Vec<Profile> = profiles.iter().filter(|p| retry.iter().any(|r| r.id == p.id)).cloned().collect();
        let calm = TestOptions { concurrency: opts.concurrency.min(4), ..opts.clone() };
        let mut tested = Vec::new();
        if !cancel.is_cancelled() {
            // Servers a split could change are tried as they are and every other way at once instead.
            let (laddered, plain): (Vec<Profile>, Vec<Profile>) = match bin {
                Ok(_) if ladder && *kind == TestKind::Real => {
                    let inner = self.inner.lock().await;
                    again.into_iter().partition(|p| !inner.steps(p, &calm.shaping).is_empty())
                }
                _ => (Vec::new(), again),
            };
            if !plain.is_empty() {
                let (n, _, seen, _) = self.test_pass(&plain, kind, &calm, bin, cancel, around, |_| false, fresh).await;
                ok += n;
                tested.extend(seen);
            }
            if let (false, Ok(bin)) = (laddered.is_empty(), bin) {
                let (n, seen) = self.ladder_pass(&laddered, &calm, bin, cancel, around, Tries::AsIsAndSteps).await;
                ok += n;
                tested.extend(seen);
            }
        }
        // Cancelled during the second try: the first result stands.
        for r in retry.into_iter().filter(|r| !tested.contains(&r.id)) {
            self.record_test(r, kind, around).await;
        }
        (ok, failed)
    }

    /// A real test of a list, which may be long and mostly dead. Ports are tried first, many at once, and only servers
    /// whose port opens get the real test. A port that stays silent gets a longer second try
    /// while the others are tested, so the good servers answer within seconds.
    async fn test_reachable(self: &Arc<Self>, profiles: &[Profile], way: &Way<'_>) -> (usize, Option<anyhow::Error>) {
        let Way { opts, bin, cancel, around, ladder, knocks, .. } = *way;
        let at_once = (opts.concurrency * 16).min(256);
        // The ones that worked last time go first, fastest first, so good answers come in at once.
        let entered: Vec<Profile> = {
            let inner = self.inner.lock().await;
            let mut order: Vec<&Profile> = profiles.iter().collect();
            order.sort_by_key(|p| match inner.results.get(&p.id).and_then(|r| r.real.as_ref()) {
                Some(LastResult::Ok { ms, .. }) => *ms,
                None => u32::MAX - 1,
                Some(_) => u32::MAX,
            });
            order.into_iter().map(|p| inner.with_entry(p)).collect()
        };
        if !knocks {
            return self.test_eager(&entered, way).await;
        }
        let (open, silent) = tester::knock(entered, std::time::Duration::from_millis(700), at_once, cancel).await;
        let real = |list: Vec<Profile>| async move {
            if list.is_empty() {
                return (0, None);
            }
            self.test_eager(&list, way).await
        };
        let late = async {
            let again = silent.into_iter().map(|(p, _)| p).collect();
            let before = self.conn_gen.load(std::sync::atomic::Ordering::SeqCst);
            let (mut open, mut closed) = tester::knock(again, std::time::Duration::from_secs(4).min(opts.timeout), at_once, cancel).await;
            // VPN mode came on meanwhile, so the kill switch may have closed the ports, not the servers.
            if self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != before && self.in_vpn().await {
                open.extend(closed.drain(..).map(|(p, _)| p));
            }
            // A decoy or an entry server goes to another address, so a closed port doesn't settle those.
            let (hidden, closed): (Vec<_>, Vec<_>) = {
                let past = futures::future::join_all(closed.iter().map(|(p, _)| async { ladder && bin.is_ok() && (vpn_core::chain::own(p).is_some() || vpn_core::decoy::goes_past(p).await) })).await;
                let (a, b): (Vec<_>, Vec<_>) = closed.into_iter().zip(past).partition(|(_, past)| *past);
                (a.into_iter().map(|(c, _)| c).collect(), b.into_iter().map(|(c, _)| c).collect())
            };
            if !cancel.is_cancelled() {
                self.record_closed(closed, around).await;
            }
            let decoys = self.test_hidden(hidden, opts, way);
            let ((ok, failed), n) = tokio::join!(real(open), decoys);
            (ok + n, failed)
        };
        let ((a, first), (b, second)) = tokio::join!(real(open), late);
        (a + b, first.or(second))
    }

    /// Tries servers whose port stayed closed with a decoy and through their entry server, and returns how many work so.
    async fn test_hidden(self: &Arc<Self>, hidden: Vec<(Profile, String)>, opts: &TestOptions, way: &Way<'_>) -> usize {
        let Way { bin, cancel, around, .. } = *way;
        let Ok(bin) = bin else { return 0 };
        if hidden.is_empty() || cancel.is_cancelled() {
            return 0;
        }
        self.doubt(hidden.iter().map(|(p, _)| &p.id), opts.timeout.as_secs()).await;
        let list: Vec<Profile> = hidden.iter().map(|(p, _)| p.clone()).collect();
        let opts = TestOptions { eager: true, shared: None, ..opts.clone() };
        let (n, seen) = self.ladder_pass(&list, &opts, bin, cancel, around, Tries::Decoy).await;
        if !cancel.is_cancelled() {
            self.record_closed(hidden.into_iter().filter(|(p, _)| !seen.contains(&p.id)).collect(), around).await;
        }
        n
    }

    /// Servers whose port stayed closed.
    async fn record_closed(&self, closed: Vec<(Profile, String)>, around: bool) {
        for (p, reason) in closed {
            let reason = unreachable_reason(&p).map_or(reason, str::to_string);
            self.record_test(tester::TestResult { id: p.id, outcome: Outcome::Failed { reason }, via_vpn: false, country: None }, &TestKind::Real, around).await;
        }
    }

    /// Whether VPN mode is on or coming on.
    async fn in_vpn(&self) -> bool {
        let inner = self.inner.lock().await;
        inner.vpn.is_some() || inner.settings.vpn_mode && inner.phase != ConnPhase::Off
    }

    /// Tests servers whose second try comes on its own, so failures are recorded at once. Only the ones a split could
    /// change wait for the end, to be tried with each split.
    async fn test_eager(self: &Arc<Self>, profiles: &[Profile], way: &Way<'_>) -> (usize, Option<anyhow::Error>) {
        let Way { opts, bin, cancel, around, fresh, ladder, .. } = *way;
        // Cancelled during the port check, so there is no need to start Xray for the whole list.
        if cancel.is_cancelled() {
            return (0, None);
        }
        let opts = TestOptions { eager: true, ..opts.clone() };
        let laddered: std::collections::HashSet<String> = if ladder {
            let inner = self.inner.lock().await;
            profiles.iter().filter(|p| !inner.steps(p, &opts.shaping).is_empty()).map(|p| p.id.clone()).collect()
        } else {
            Default::default()
        };
        let (mut ok, held, _, failed) = self.test_pass(profiles, &TestKind::Real, &opts, bin, cancel, around, move |id| laddered.contains(id), fresh).await;
        let mut tested = Vec::new();
        if let (false, false, Ok(bin)) = (held.is_empty(), cancel.is_cancelled(), bin) {
            let again: Vec<Profile> = profiles.iter().filter(|p| held.iter().any(|r| r.id == p.id)).cloned().collect();
            // These run once per split, side by side, and the shared turns would make them queue for each other.
            let opts = TestOptions { shared: None, ..opts };
            let (n, seen) = self.ladder_pass(&again, &opts, bin, cancel, around, Tries::Steps).await;
            ok += n;
            tested = seen;
        }
        for r in held.into_iter().filter(|r| !tested.contains(&r.id)) {
            self.record_test(r, &TestKind::Real, around).await;
        }
        (ok, failed)
    }

    /// A real test on a phone, where lists are long and most of their servers may be dead. Ports are tried first, many
    /// at once, and only servers whose port opens get the real test. They get it in waves, so the quick ones answer
    /// at once and no server waits for a silent one.
    async fn test_in_waves(self: &Arc<Self>, profiles: &[Profile], way: &Way<'_>) -> (usize, Option<anyhow::Error>) {
        use futures::StreamExt;
        const PORTS: usize = 256;
        /// Each wave runs an Xray of its own.
        const WAVES: usize = 3;
        /// How long a wave gathers servers, from the first one on. Later ones are bigger and rarer.
        const GATHER: [u64; 4] = [150, 500, 1000, 2000];
        /// How long a server can stay without an answer before the splits are tried beside its own try.
        const LADDER_AFTER: std::time::Duration = std::time::Duration::from_millis(2500);
        let Way { opts, bin, cancel, around, fresh, ladder, .. } = *way;
        // Each wave takes its own turns, so one full of silent servers doesn't hold up the next.
        let opts = &TestOptions { eager: true, shared: None, ..opts.clone() };
        // The ones that worked last time go first, fastest first, so good answers come in at once.
        let (entered, laddered) = {
            let inner = self.inner.lock().await;
            let mut order: Vec<&Profile> = profiles.iter().collect();
            order.sort_by_key(|p| match inner.results.get(&p.id).and_then(|r| r.real.as_ref()) {
                Some(LastResult::Ok { ms, .. }) => *ms,
                None => u32::MAX - 1,
                Some(_) => u32::MAX,
            });
            let entered: Vec<Profile> = order.into_iter().map(|p| inner.with_entry(p)).collect();
            // Failures of these wait for the tries with each split. The others are recorded at once.
            let laddered: std::collections::HashSet<String> = entered.iter().filter(|p| ladder && !inner.steps(p, &opts.shaping).is_empty()).map(|p| p.id.clone()).collect();
            (entered, Arc::new(laddered))
        };
        let (tx, mut knocked) = mpsc::unbounded_channel();
        let (shut, mut closed) = mpsc::unbounded_channel();
        let knocking = async move {
            let tell = |p: Profile, reason| match reason {
                None => drop(tx.send(p)),
                Some(reason) => drop(shut.send((p, reason))),
            };
            tester::knock_each(entered, std::time::Duration::from_millis(700), std::time::Duration::from_secs(4).min(opts.timeout), PORTS, cancel, tell).await;
            drop((tx, shut));
        };
        // On its own: the loop below must never wait for the state, as a wave it isn't running then may be next in line.
        let recording = async {
            let told = futures::stream::poll_fn(|cx| closed.poll_recv(cx));
            // A decoy or an entry server goes to another address, so a closed port doesn't settle those.
            let mut told = std::pin::pin!(
                told.map(|(p, reason)| async move { (ladder && bin.is_ok() && (vpn_core::chain::own(&p).is_some() || vpn_core::decoy::goes_past(&p).await), (p, reason)) }).buffer_unordered(PORTS)
            );
            let mut hidden = Vec::new();
            while let Some((past, c)) = told.next().await {
                if past {
                    // The decoys wait for every port, so the network can be back long before them.
                    self.doubt([&c.0.id], opts.timeout.as_secs()).await;
                    hidden.push(c);
                } else {
                    self.record_closed(vec![c], around).await;
                }
            }
            self.test_hidden(hidden, opts, way).await
        };
        let testing = async {
            let mut waves = futures::stream::FuturesUnordered::new();
            let (mut ok, mut failed) = (0, None);
            let (mut open, mut since, mut sent, mut all_in): (Vec<Profile>, _, usize, bool) = (Vec::new(), tokio::time::Instant::now(), 0, false);
            loop {
                let gathered = since + std::time::Duration::from_millis(if all_in { 0 } else { GATHER[sent.min(GATHER.len() - 1)] });
                tokio::select! {
                    next = knocked.recv(), if !all_in => match next {
                        Some(p) => {
                            if open.is_empty() {
                                since = tokio::time::Instant::now();
                            }
                            open.push(p);
                        }
                        None => all_in = true,
                    },
                    Some((n, err)) = waves.next(), if !waves.is_empty() => {
                        ok += n;
                        failed = failed.or(err);
                    }
                    _ = tokio::time::sleep_until(gathered), if !open.is_empty() && waves.len() < WAVES => {
                        let list = std::mem::take(&mut open);
                        // A stopped test starts nothing more.
                        if cancel.is_cancelled() {
                            continue;
                        }
                        sent += 1;
                        let laddered = laddered.clone();
                        waves.push(async move {
                            let (began, over) = (now_ms(), tokio::sync::Notify::new());
                            let hold = laddered.clone();
                            let plain = async {
                                let r = self.test_pass(&list, &TestKind::Real, opts, bin, cancel, around, move |id| hold.contains(id), fresh).await;
                                over.notify_one();
                                r
                            };
                            let splits = async {
                                tokio::select! { _ = tokio::time::sleep(LADDER_AFTER) => {}, _ = over.notified() => {} }
                                let late: Vec<Profile> = {
                                    let inner = self.inner.lock().await;
                                    let answered = |id: &str| inner.results.get(id).is_some_and(|r| matches!(r.real, Some(LastResult::Ok { .. })) && r.tested_at.is_some_and(|t| t >= began));
                                    let ids: std::collections::HashSet<&str> = list.iter().map(|p| p.id.as_str()).filter(|id| laddered.contains(*id) && !answered(id)).collect();
                                    profiles.iter().filter(|p| ids.contains(p.id.as_str())).cloned().collect()
                                };
                                match bin {
                                    Ok(bin) if !late.is_empty() && !cancel.is_cancelled() => {
                                        let opts = TestOptions { timeout: opts.timeout.saturating_sub(LADDER_AFTER).max(LADDER_AFTER), ..opts.clone() };
                                        self.ladder_runs(&late, &opts, bin, cancel, Tries::Steps).await
                                    }
                                    _ => Vec::new(),
                                }
                            };
                            let ((mut n, held, _, err), runs) = tokio::join!(plain, splits);
                            let again: Vec<Profile> = profiles.iter().filter(|p| held.iter().any(|r: &tester::TestResult| r.id == p.id)).cloned().collect();
                            let (more, tested) = self.record_ladder(&again, &runs, around).await;
                            n += more;
                            for r in held.into_iter().filter(|r| !tested.contains(&r.id)) {
                                self.record_test(r, &TestKind::Real, around).await;
                            }
                            (n, err)
                        });
                    }
                    else => break,
                }
            }
            (ok, failed)
        };
        let ((), n, (ok, failed)) = tokio::join!(knocking, recording, testing);
        (ok + n, failed)
    }

    /// The second try of servers a split could change, with each step that changes them, all at once. Returns how many
    /// worked and the servers it recorded. Without a try as they are, only servers a step helps are recorded.
    async fn ladder_pass(&self, profiles: &[Profile], opts: &TestOptions, bin: &std::path::Path, cancel: &CancellationToken, around: bool, tries: Tries) -> (usize, Vec<String>) {
        let runs = self.ladder_runs(profiles, opts, bin, cancel, tries).await;
        self.record_ladder(profiles, &runs, around).await
    }

    async fn ladder_runs(&self, profiles: &[Profile], opts: &TestOptions, bin: &std::path::Path, cancel: &CancellationToken, tries: Tries) -> LadderRuns {
        use vpn_core::antifilter::Step;
        let ways: Vec<(Option<Step>, Vec<Profile>)> = {
            let inner = self.inner.lock().await;
            let mut ways = if tries != Tries::AsIsAndSteps { vec![] } else { vec![(None, profiles.iter().map(|p| inner.with_entry(p)).collect::<Vec<_>>())] };
            let steps: &[Step] = if tries == Tries::Decoy { &[Step::Decoy, Step::Entry] } else { &[Step::Split, Step::Ff, Step::Decoy, Step::Entry] };
            for step in steps.iter().copied().filter(|s| *s != Step::Decoy || !inner.decoy_barred()) {
                let list: Vec<Profile> = profiles.iter().filter(|p| inner.steps(p, &opts.shaping).contains(&step)).map(|p| inner.by(step, p)).collect();
                if !list.is_empty() {
                    ways.push((Some(step), list));
                }
            }
            ways
        };
        let began = now_ms();
        let runs = futures::future::join_all(ways.iter().map(|(step, list)| async move {
            let mut got = Vec::new();
            if let Err(e) = tester::real_delay_all(bin, list, opts, cancel, |r| got.push(r.clone())).await {
                tracing::info!("a second try with {step:?} could not run: {e:#}");
            }
            (*step, got)
        }))
        .await;
        if self.offline_at.load(std::sync::atomic::Ordering::SeqCst) >= began {
            self.doubt(profiles.iter().map(|p| &p.id), opts.timeout.as_secs()).await;
        }
        runs
    }

    /// Records what `ladder_runs` found for `profiles`. The mildest way that works is kept for the server on this
    /// network, and none when it works as it is. Servers no split helped are left out when they weren't tried as they are.
    async fn record_ladder(&self, profiles: &[Profile], runs: &LadderRuns, around: bool) -> (usize, Vec<String>) {
        let (mut ok, mut seen) = (0usize, Vec::new());
        for p in profiles {
            let worked = runs.iter().find_map(|(step, got)| got.iter().find(|r| r.id == p.id && matches!(r.outcome, Outcome::Ok { .. })).map(|r| (*step, r.clone())));
            let r = match worked {
                Some((step, r)) => {
                    self.set_split(p, step).await;
                    ok += 1;
                    r
                }
                // Not tested as it is (the run was cancelled or couldn't start): the first try's result stands.
                None => match runs.iter().find(|(step, _)| step.is_none()).and_then(|(_, got)| got.iter().find(|r| r.id == p.id)) {
                    Some(r) => {
                        let mut r = r.clone();
                        if let (Outcome::Failed { reason }, Some(why)) = (&mut r.outcome, known_reason(p)) {
                            *reason = why.to_string();
                        }
                        r
                    }
                    None => continue,
                },
            };
            if !matches!(r.outcome, Outcome::Cancelled) {
                seen.push(p.id.clone());
            }
            self.record_test(r, &TestKind::Real, around).await;
        }
        (ok, seen)
    }

    /// Keeps the way past the filter that made `p` work on this network, or none.
    async fn set_split(&self, p: &Profile, step: Option<vpn_core::antifilter::Step>) {
        use vpn_core::antifilter::Step;
        let changed = {
            let mut inner = self.inner.lock().await;
            let e = inner.results.entry(p.id.clone()).or_default();
            std::mem::replace(&mut e.split, step) != step
        };
        if changed {
            let how = match step {
                Some(Step::Split) => "with the TLS split",
                Some(Step::Ff) => "with F&F",
                Some(Step::Decoy) => "with a decoy",
                Some(Step::Entry) => "through its entry server",
                None => "as it is again",
            };
            self.push_log("info", "app", format!("{} works {how} on this network, so it connects that way here", p.name));
        }
    }

    /// One round of tests. Failures of servers `hold` names are held back and returned instead of recorded. Also returns
    /// the servers it recorded.
    #[allow(clippy::too_many_arguments)]
    async fn test_pass(
        self: &Arc<Self>,
        profiles: &[Profile],
        kind: &TestKind,
        opts: &TestOptions,
        bin: &Result<PathBuf>,
        cancel: &CancellationToken,
        around: bool,
        hold: impl Fn(&str) -> bool + Send + 'static,
        fresh: bool,
    ) -> (usize, Vec<tester::TestResult>, Vec<String>, Option<anyhow::Error>) {
        let (tx, mut rx) = mpsc::unbounded_channel::<tester::TestResult>();
        // OpenVPN servers get their own reachability check since Xray can't run them. The others go through their
        // subscription's entry server, as a connect would.
        // `fresh` tries servers as they are and drops a kept split for each that works so.
        let as_is: HashMap<String, Profile> = if fresh { profiles.iter().map(|p| (p.id.clone(), p.clone())).collect() } else { HashMap::new() };
        let profiles: Vec<Profile> = {
            let inner = self.inner.lock().await;
            profiles.iter().map(|p| if fresh { inner.with_entry(p) } else { inner.ready(p) }).collect()
        };
        // These say more than the probe's own error.
        let reasons: HashMap<String, &'static str> = profiles.iter().filter_map(|p| known_reason(p).map(|r| (p.id.clone(), r))).collect();
        let updater = {
            let me = self.clone();
            let kind = kind.clone();
            let timeout_secs = opts.timeout.as_secs();
            tokio::spawn(async move {
                let (mut ok, mut held, mut seen) = (0usize, Vec::new(), Vec::new());
                while let Some(mut r) = rx.recv().await {
                    if let (Outcome::Failed { reason }, Some(why), TestKind::Real) = (&mut r.outcome, reasons.get(&r.id), &kind) {
                        *reason = why.to_string();
                    }
                    if matches!(r.outcome, Outcome::Failed { .. }) {
                        me.doubt([&r.id], timeout_secs).await;
                        if hold(&r.id) {
                            held.push(r);
                            continue;
                        }
                    }
                    if matches!(r.outcome, Outcome::Ok { .. }) {
                        ok += 1;
                        if let Some(p) = as_is.get(&r.id) {
                            me.set_split(p, None).await;
                        }
                    }
                    if !matches!(r.outcome, Outcome::Cancelled) {
                        seen.push(r.id.clone());
                    }
                    me.record_test(r, &kind, around).await;
                }
                (ok, held, seen)
            })
        };
        let send = |r: &tester::TestResult| {
            let _ = tx.send(r.clone());
        };
        let (ovpn, xray): (Vec<Profile>, Vec<Profile>) = profiles.iter().cloned().partition(|p| matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }));
        let ovpn_task = {
            let (tx, opts, cancel) = (tx.clone(), opts.clone(), cancel.clone());
            tokio::spawn(async move { tester::reach_openvpn_all(&ovpn, &opts, &cancel, |r| drop(tx.send(r.clone()))).await })
        };
        let failed = match kind {
            _ if xray.is_empty() => None,
            TestKind::Ping => {
                tester::tcp_ping_all(&xray, opts, cancel, send).await;
                None
            }
            TestKind::Real => match bin {
                Ok(bin) => tester::real_delay_all(bin, &xray, opts, cancel, send).await.err(),
                Err(e) => Some(anyhow::anyhow!("{e:#}")),
            },
            // speed_batch runs these.
            TestKind::Speed => None,
        };
        let _ = ovpn_task.await;
        drop(tx);
        let (ok, held, seen) = updater.await.unwrap_or_default();
        (ok, held, seen, failed)
    }

    /// Notes when the network is gone, for as long as the set is kept.
    fn watch_line(self: &Arc<Self>) -> tokio::task::JoinSet<()> {
        let mut line = tokio::task::JoinSet::new();
        let me = self.clone();
        line.spawn(async move {
            loop {
                me.line_is_down();
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
        });
        line
    }

    fn line_is_down(&self) -> bool {
        // With a VPN on, asking takes a list of the adapters and routes. Servers often fail many at once.
        let mut line = self.line.lock().unwrap_or_else(|e| e.into_inner());
        if now_ms() < line.0 + 50 {
            return line.1;
        }
        let down = vpn_core::netenv::offline();
        #[cfg(test)]
        let down = down || self.unplugged.load(std::sync::atomic::Ordering::SeqCst);
        if down {
            self.offline_at.store(now_ms(), std::sync::atomic::Ordering::SeqCst);
        }
        *line = (now_ms(), down);
        down
    }

    /// Whether a test that fails now may have failed because the network was gone for a part of it.
    fn cut_short(&self, timeout_secs: u64) -> bool {
        // A server gets up to two tries.
        self.line_is_down() || self.offline_at.load(std::sync::atomic::Ordering::SeqCst) + timeout_secs * 2000 > now_ms()
    }

    /// Notes that a failure of these servers says nothing about them, when the network is or was just gone or traffic is blocked.
    async fn doubt(&self, ids: impl IntoIterator<Item = &String>, timeout_secs: u64) {
        if !self.blocked.load(std::sync::atomic::Ordering::SeqCst) && !self.cut_short(timeout_secs) {
            return;
        }
        if let Some(t) = self.inner.lock().await.testing.as_mut() {
            t.doubtful.extend(ids.into_iter().cloned());
        }
    }

    async fn record_test(&self, r: tester::TestResult, kind: &TestKind, around: bool) {
        let Some(last) = to_last(&r.outcome) else { return };
        let country = self.learn_tested(&r).await;
        let (done, total) = {
            let mut inner = self.inner.lock().await;
            // The kill switch blocks the test's name lookups and the engine's own traffic, and without a network
            // nothing answers, so a failure says nothing about the server. Saving it could get the server removed as failed.
            let needs_decoy = inner.results.get(&r.id).is_some_and(|r| r.split == Some(vpn_core::antifilter::Step::Decoy))
                || inner.profiles.iter().any(|p| p.id == r.id && vpn_core::decoy::needed(&inner.with_entry(p)));
            let unclear =
                self.blocked.load(std::sync::atomic::Ordering::SeqCst) || inner.testing.as_ref().is_some_and(|t| t.doubtful.contains(&r.id)) || self.cut_short(inner.settings.test_timeout_secs);
            let no_decoy = needs_decoy && inner.decoy_barred();
            if matches!(last, LastResult::Failed { .. }) && (unclear || no_decoy) {
                self.unsaved_failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                if !unclear {
                    self.unsaved_decoys.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                if let Some(t) = inner.testing.as_mut() {
                    t.count(&r.id);
                }
                return;
            }
            let e = inner.results.entry(r.id.clone()).or_default();
            match kind {
                TestKind::Ping => e.ping = Some(last.clone()),
                TestKind::Real => {
                    e.real = Some(last.clone());
                    e.via_vpn = r.via_vpn;
                    e.direct_around_vpn = around && !r.via_vpn && matches!(last, LastResult::Ok { .. });
                }
                TestKind::Speed => {}
            }
            e.tested_at = Some(now_ms());
            match last {
                LastResult::Ok { .. } if *kind == TestKind::Real => inner.learned(&r.id, udp::Seen::Worked),
                LastResult::Failed { .. } if *kind == TestKind::Real => inner.learned(&r.id, udp::Seen::Failed),
                _ => {}
            }
            let t = inner.testing.as_mut().map(|t| {
                let waited = t.count(&r.id);
                match last {
                    LastResult::Failed { .. } if waited && *kind == TestKind::Real => drop(t.failed.insert(r.id.clone())),
                    LastResult::Ok { .. } if *kind == TestKind::Real => {
                        t.failed.remove(&r.id);
                        t.passed.push(r.id.clone());
                    }
                    _ => {}
                }
                (t.done, t.total)
            });
            t.unwrap_or((0, 0))
        };
        let _ = self.events.send(Event::TestResult { id: r.id, kind: kind.clone(), result: last, done, total, country });
    }

    /// Download speed, one server at a time by default since they share the line. OpenVPN servers run in VPN mode
    /// only, so only the live one is measured, through the live connection. Failures aren't retried: a speed test
    /// costs traffic, and a server that answered the delay test but fails here is the slow kind this test is for.
    async fn speed_batch(self: &Arc<Self>, profiles: &[Profile], concurrency: Option<usize>, cancel: &CancellationToken) -> (usize, Option<anyhow::Error>) {
        // A tunnel is up (VPN mode or another VPN): reach servers from the real adapter, as delay tests do, so a test
        // doesn't run inside TunRay's own tunnel. Around another VPN, only servers whose delay test answered that way.
        let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        let (opts, live_ovpn, around) = {
            let inner = self.inner.lock().await;
            let live_ovpn = inner.vpn.as_ref().filter(|_| inner.phase == ConnPhase::On).map(|v| v.0.id.clone());
            let own_tunnel = inner.vpn.is_some();
            let around: std::collections::HashSet<String> = match &interface {
                Some(_) => profiles.iter().filter(|p| own_tunnel || inner.results.get(&p.id).is_some_and(|r| r.direct_around_vpn)).map(|p| p.id.clone()).collect(),
                None => Default::default(),
            };
            (speed_options(&inner.settings, concurrency, Some(self.hold_tests.subscribe())), live_ovpn, around)
        };
        let opts = self.with_progress(opts);
        let profiles: Vec<Profile> = {
            let inner = self.inner.lock().await;
            profiles.iter().map(|p| inner.ready(p)).collect()
        };
        let (ovpn, xray): (Vec<Profile>, Vec<Profile>) = profiles.iter().cloned().partition(|p| matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }));
        let mut ok = 0usize;
        for p in &ovpn {
            let outcome = if live_ovpn.as_deref() == Some(p.id.as_str()) && !cancel.is_cancelled() {
                tokio::select! { r = Self::measure_current(None, &opts, &p.id) => r.into(), _ = cancel.cancelled() => tester::SpeedOutcome::Cancelled }
            } else if cancel.is_cancelled() {
                tester::SpeedOutcome::Cancelled
            } else {
                tester::SpeedOutcome::Unsupported { reason: OPENVPN_SPEED.into() }
            };
            ok += usize::from(matches!(outcome, tester::SpeedOutcome::Ok { .. }));
            self.record_speed(&p.id, outcome, true).await;
        }
        if xray.is_empty() {
            return (ok, None);
        }
        let bin = match self.cores.active_binary() {
            Ok((_, b)) => b,
            Err(e) => return (ok, Some(anyhow::anyhow!("{e:#}"))),
        };
        let (tx, mut rx) = mpsc::unbounded_channel::<tester::SpeedResult>();
        let updater = {
            let me = self.clone();
            tokio::spawn(async move {
                let mut ok = 0usize;
                while let Some(r) = rx.recv().await {
                    ok += usize::from(matches!(r.outcome, tester::SpeedOutcome::Ok { .. }));
                    me.record_speed(&r.id, r.outcome, true).await;
                }
                ok
            })
        };
        let (direct, routed): (Vec<Profile>, Vec<Profile>) = xray.into_iter().partition(|p| around.contains(&p.id));
        let mut failed = None;
        for (group, interface) in [(routed, None), (direct, interface)] {
            if group.is_empty() || cancel.is_cancelled() {
                continue;
            }
            let opts = tester::SpeedOptions { interface, ..opts.clone() };
            if let Err(e) = tester::speed_all(&bin, &group, &opts, cancel, |r| drop(tx.send(r.clone()))).await {
                failed.get_or_insert(e);
            }
        }
        drop(tx);
        (ok + updater.await.unwrap_or(0), failed)
    }

    /// On a phone, whose app shows the speed as it's measured, the speeds of a test go out as events.
    fn with_progress(&self, mut opts: tester::SpeedOptions) -> tester::SpeedOptions {
        if cfg!(target_os = "android") {
            let (tx, mut rx) = mpsc::unbounded_channel::<tester::SpeedNow>();
            opts.progress = Some(tx);
            let events = self.events.clone();
            tokio::spawn(async move {
                while let Some(n) = rx.recv().await {
                    let _ = events.send(Event::SpeedNow { id: n.id, bytes_per_sec: n.bytes_per_sec });
                }
            });
        }
        opts
    }

    /// One download through the live connection: its SOCKS port, or wherever Windows routes it (the tunnel) in VPN mode.
    async fn measure_current(proxy: Option<String>, opts: &tester::SpeedOptions, id: &str) -> Result<tester::SpeedSample, String> {
        let client = tester::speed_client(proxy.as_deref())?;
        tester::download(&client, &tester::speed_url(&opts.url, opts.max_bytes), opts, id).await
    }

    /// Saves a speed result. `counted` moves the running test's progress along.
    async fn record_speed(self: &Arc<Self>, id: &str, outcome: tester::SpeedOutcome, counted: bool) -> Option<SpeedResult> {
        let result = to_speed(outcome)?;
        let (done, total) = {
            let mut inner = self.inner.lock().await;
            let progress = if counted {
                inner.testing.as_mut().map(|t| {
                    t.count(id);
                    (t.done, t.total)
                })
            } else {
                None
            };
            // Under the kill switch's block or without a network a failure says nothing about the server, as with delay tests.
            if matches!(result, SpeedResult::Failed { .. }) && (self.blocked.load(std::sync::atomic::Ordering::SeqCst) || self.cut_short(inner.settings.test_timeout_secs)) {
                if counted {
                    self.unsaved_failures.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
                return Some(result);
            }
            if inner.profiles.iter().any(|p| p.id == id) {
                let e = inner.results.entry(id.to_string()).or_default();
                e.speed = Some(result.clone());
                e.speed_at = Some(now_ms());
                // Each server of a run takes seconds, so its result is saved at once: an app closed halfway through
                // a long run keeps what was measured.
                if counted {
                    self.persist_later(&inner, &[RESULTS]);
                } else {
                    self.persist(&inner);
                }
            }
            progress.unwrap_or((0, 0))
        };
        let _ = self.events.send(Event::SpeedResult { id: id.to_string(), result: result.clone(), done, total });
        Some(result)
    }

    /// Download speed through the connection in use, saved as the live server's speed.
    pub async fn speed_test_current(self: &Arc<Self>) -> Result<SpeedResult> {
        let (live, proxy, opts) = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::On {
                bail!("Connect first to test this connection's speed");
            }
            if inner.testing.as_ref().is_some_and(speed_ahead) {
                bail!("A speed test is already running");
            }
            let vpn = inner.vpn.as_ref().map(|v| v.0.id.clone());
            let live = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| vpn.clone());
            // As with the health checks: VPN mode goes through the tunnel, the other modes through the SOCKS port.
            let proxy = if vpn.is_some() { None } else { inner.session.as_ref().map(|s| s.socks_url()) };
            if vpn.is_none() && proxy.is_none() {
                bail!("Connect first to test this connection's speed");
            }
            // Taken under the lock, so a speed test of servers can't start in between.
            if self.speed_current.swap(true, std::sync::atomic::Ordering::SeqCst) {
                bail!("A speed test is already running");
            }
            (live, proxy, speed_options(&inner.settings, None, None))
        };
        let opts = self.with_progress(opts);
        let r = Self::measure_current(proxy, &opts, live.as_deref().unwrap_or_default()).await;
        self.speed_current.store(false, std::sync::atomic::Ordering::SeqCst);
        let outcome: tester::SpeedOutcome = r.into();
        // A disconnect or switch during the download says nothing about the server it started on.
        let same = {
            let inner = self.inner.lock().await;
            let now = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.clone()));
            inner.phase == ConnPhase::On && now == live
        };
        if !same {
            bail!("The connection changed during the speed test, so its result wasn't saved");
        }
        let saved = match &live {
            Some(id) => self.record_speed(id, outcome.clone(), false).await,
            None => None,
        };
        Ok(saved.or_else(|| to_speed(outcome)).unwrap_or(SpeedResult::Failed { reason: "The test did not finish".into() }))
    }

    pub async fn probe_url(&self) -> String {
        self.inner.lock().await.settings.probe_url.clone()
    }

    pub async fn cancel_test(&self) {
        if let Some(t) = self.inner.lock().await.testing.as_mut() {
            t.next.clear();
            t.paused = false;
            t.cancel.cancel();
        }
    }

    /// On disconnect: stops a background retest, which is only for while connected, and clears the traffic totals
    /// now rather than on the next tick, so a quick reconnect counts from zero.
    fn end_connected_work(&self, inner: &Inner) {
        if let Some(t) = inner.testing.as_ref().filter(|t| t.background.is_some()) {
            t.cancel.cancel();
        }
        if let Ok(mut t) = self.traffic.lock() {
            *t = Default::default();
        }
    }

    /// One app connection starts or stops watching the live traffic.
    pub fn watch_traffic(&self, on: bool) {
        use std::sync::atomic::Ordering::SeqCst;
        if on {
            self.traffic_watchers.fetch_add(1, SeqCst);
        } else {
            let _ = self.traffic_watchers.try_update(SeqCst, SeqCst, |n| n.checked_sub(1));
        }
    }

    /// Run once a second. Reads the live core's counters while someone watches, and forgets the totals once the
    /// connection is off, so the next one counts from zero.
    async fn tick_traffic(self: &Arc<Self>) {
        use std::sync::atomic::Ordering::SeqCst;
        let watched = self.traffic_watchers.load(SeqCst) > 0;
        let counted = self.traffic.lock().is_ok_and(|t| t.1.is_some());
        // With automatic switching on, the counters are also read every 2 s while nobody watches, to notice a server
        // that stopped answering.
        let even = self.ticks.fetch_add(1, SeqCst).is_multiple_of(2);
        let (phase, vpn, port, generation, guard) = {
            let inner = self.inner.lock().await;
            let guard = inner.settings.auto_switch && inner.phase == ConnPhase::On;
            (inner.phase.clone(), inner.vpn.is_some(), inner.session.as_ref().and_then(|s| s.metrics_port), self.conn_gen.load(SeqCst), guard)
        };
        if !watched && !counted && !guard {
            return;
        }
        if phase == ConnPhase::Off {
            if counted && let Ok(mut t) = self.traffic.lock() {
                *t = Default::default();
            }
            return;
        }
        if !(watched || guard && even) || phase != ConnPhase::On || self.traffic_busy.swap(true, SeqCst) {
            return;
        }
        let reading = if vpn {
            self.svc_traffic().await
        } else if let Some(port) = port {
            // Another connect picks new ports, so the generation and port together name this core.
            vpn_core::xray::stats::read(port).await.ok().map(|c| ((generation << 16) | u64::from(port), c))
        } else {
            None
        };
        self.traffic_busy.store(false, SeqCst);
        let Some((source, counters)) = reading else { return };
        // An older VPN-mode service sends no count of what came back from the server, which would read as a stall.
        let counts_server = !vpn || self.svc_version.lock().ok().and_then(|g| g.as_ref().map(|(_, v)| *v)).is_some_and(|v| v >= vpn_svc::proto::SWAP_VERSION);
        let stalled = guard && counts_server && self.stall.lock().is_ok_and(|mut s| s.sample(source, counters, std::time::Instant::now()));
        if stalled && !self.recovering.load(SeqCst) {
            let me = self.clone();
            tokio::spawn(async move { me.after_miss("while apps got no answer", true).await });
        }
        let t = match self.traffic.lock() {
            Ok(mut g) => {
                let t = g.0.sample(source, counters, std::time::Instant::now());
                g.1 = Some(TrafficTotals { up_total: t.up_total, down_total: t.down_total });
                t
            }
            Err(_) => return,
        };
        if !watched {
            return;
        }
        let _ = self.events.send(Event::Traffic { up_per_sec: t.up_per_sec, down_per_sec: t.down_per_sec, up_total: t.up_total, down_total: t.down_total });
    }

    /// VPN mode's counters from the service, when the link is up and the service is new enough to give them. Never
    /// starts the service or a link to it.
    async fn svc_traffic(self: &Arc<Self>) -> Option<(u64, vpn_core::xray::stats::Counters)> {
        let link = self.svc.lock().await.clone().filter(|l| l.alive())?;
        let ask = std::time::Duration::from_secs(3);
        let known = self.svc_version.lock().ok().and_then(|g| g.as_ref().filter(|(w, _)| w.upgrade().is_some_and(|l| Arc::ptr_eq(&l, &link))).map(|(_, v)| *v));
        let version = match known {
            Some(v) => v,
            None => {
                let hello = tokio::time::timeout(ask, link.call(vpn_svc::proto::Request::Hello)).await.ok()?.ok()?;
                let v = serde_json::from_value::<vpn_svc::proto::Hello>(hello).ok()?.version;
                if let Ok(mut g) = self.svc_version.lock() {
                    *g = Some((Arc::downgrade(&link), v));
                }
                v
            }
        };
        if version < vpn_svc::proto::TRAFFIC_VERSION {
            return None;
        }
        let reply = tokio::time::timeout(ask, link.call(vpn_svc::proto::Request::Traffic)).await.ok()?.ok()?;
        let t: vpn_svc::proto::Traffic = serde_json::from_value::<Option<_>>(reply).ok()??;
        // The top bit keeps the service's session numbers apart from App ports cores.
        Some(((1 << 63) | t.session, vpn_core::xray::stats::Counters { up: t.up, down: t.down, server_down: t.server_down }))
    }

    /// Run every 30 seconds. Starts the background retest when it's on and due.
    async fn maybe_retest(self: &Arc<Self>) {
        use std::sync::atomic::Ordering::SeqCst;
        let (every, since, busy) = {
            let inner = self.inner.lock().await;
            let busy = inner.testing.is_some() || self.speed_current.load(SeqCst) || self.recovering.load(SeqCst) || self.blocked.load(SeqCst) || self.held_up.load(SeqCst) || inner.on_dns();
            (inner.settings.retest_minutes, inner.since.filter(|_| inner.phase == ConnPhase::On), busy)
        };
        if crate::resilience::retest_due(every, since, self.retest_last.load(SeqCst), now_ms(), busy) {
            self.background_retest().await;
        }
    }

    /// Starts a real test of the live server's group, at most 200 servers with the live one first, 4 at a time.
    async fn background_retest(self: &Arc<Self>) {
        self.settle_network().await;
        let (profiles, cancel) = {
            let mut inner = self.inner.lock().await;
            let live = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.clone()));
            let Some(live) = live.filter(|_| inner.phase == ConnPhase::On && inner.testing.is_none()) else { return };
            let Some(group) = inner.profiles.iter().find(|p| p.id == live).map(|p| p.group.clone()) else { return };
            let vpn_mode = inner.settings.vpn_mode;
            let mut profiles: Vec<Profile> = inner.profiles.iter().filter(|p| p.group == group && (vpn_mode || !matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }))).cloned().collect();
            profiles.sort_by_key(|p| p.id != live);
            profiles.truncate(crate::resilience::RETEST_MAX);
            let t = Testing { background: Some(live), ..Testing::new(TestKind::Real, profiles.iter().map(|p| p.id.clone()), RETEST_CONCURRENCY) };
            let cancel = t.cancel.clone();
            inner.testing = Some(t);
            self.retest_last.store(now_ms(), std::sync::atomic::Ordering::SeqCst);
            (profiles, cancel)
        };
        self.push_log("info", "app", format!("Retesting {} server(s) in the background", profiles.len()));
        self.broadcast_state().await;
        let me = self.clone();
        tokio::spawn(async move { me.run_tests(profiles, TestKind::Real, Some(RETEST_CONCURRENCY), cancel).await });
    }

    /// After a background retest: moves to a much faster server when the user turned that on, through the same
    /// switch a recovery uses. The old connection stays if the new one doesn't pass its check.
    async fn move_if_faster(self: &Arc<Self>, live: String, tested: Vec<String>) {
        use std::sync::atomic::Ordering::SeqCst;
        let (from_server, results, names, last_change, holds) = {
            let inner = self.inner.lock().await;
            let now_live = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.id.clone()));
            if !inner.settings.switch_to_faster || inner.phase != ConnPhase::On || now_live.as_deref() != Some(live.as_str()) {
                return;
            }
            let from = inner.profiles.iter().find(|p| p.id == live).cloned();
            let judge = self.judge(&inner, from.as_ref());
            let results: Vec<(String, Option<u32>)> = tested
                .iter()
                .map(|id| {
                    let fits = *id == live || inner.profiles.iter().find(|p| p.id == *id).is_some_and(|p| judge.passes(p, None));
                    let ms = match inner.results.get(id).and_then(|r| r.real.clone()) {
                        Some(LastResult::Ok { ms }) if fits => Some(ms),
                        _ => None,
                    };
                    (id.clone(), ms)
                })
                .collect();
            let names: HashMap<String, String> = inner.profiles.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
            let holds = crate::resilience::Holds { blocked: self.blocked.load(SeqCst), busy: inner.testing.is_some() || self.speed_current.load(SeqCst) || self.recovering.load(SeqCst) };
            (from, results, names, inner.since.unwrap_or(0).max(self.last_switch.load(SeqCst)), holds)
        };
        let Some(best) = crate::resilience::faster_server(&live, &results, last_change, now_ms(), holds) else { return };
        let ms_of = |id: &str| results.iter().find(|(i, _)| i == id).and_then(|(_, ms)| *ms).unwrap_or(0);
        let name = |id: &str| names.get(id).cloned().unwrap_or_else(|| "the server".into());
        let (from, to, from_ms, to_ms) = (name(&live), name(&best), ms_of(&live), ms_of(&best));
        self.push_log("info", "app", format!("{to} answered in {to_ms} ms and {from} in {from_ms} ms, so TunRay is moving to {to}"));
        if !self.connect_wait(best.clone(), false).await {
            // The connect's own failure handling says what happened and brings back the old server when it can.
            self.push_log("warning", "app", format!("Moving from {from} to {to} didn't work"));
            return;
        }
        self.note_auto(from_server.as_ref(), &best);
        let title = format!("Moved to {to}");
        let detail = format!("It answered in {to_ms} ms, and {from} in {from_ms} ms.");
        self.push_log("info", "app", format!("{title}: {detail}"));
        let _ = self.events.send(Event::Notice {
            level: "info".into(),
            title,
            detail: Some(detail),
            kind: Some("moved_faster".into()),
            server: Some(to),
            kept: Some(from),
            diagnosis: None,
            amount: Some(u64::from(to_ms)),
            cause: None,
            other_vpn: None,
            tried_ways: false,
        });
    }

    fn watch_session(self: &Arc<Self>, mut events: broadcast::Receiver<CoreEvent>, core: vpn_core::xray::process::LiveHandle) {
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                // A burst of log lines can lag the channel. Skip ahead instead of ending the watcher.
                let ev = match events.recv().await {
                    Ok(ev) => ev,
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                };
                match ev {
                    CoreEvent::GaveUp { reason } => {
                        me.core_gave_up(&core, reason).await;
                        return;
                    }
                    CoreEvent::Exited { restarting: true, attempt, .. } => me.notice("warning", "The engine stopped and is restarting", Some(format!("Attempt {attempt}"))),
                    CoreEvent::Log(line) => me.on_core_line(line).await,
                    _ => {}
                }
            }
        });
    }

    async fn apply_system_proxy(&self) {
        let inner = self.inner.lock().await;
        let port = inner.session.as_ref().and_then(|s| s.local.system_port);
        let want = inner.want_system_proxy;
        let bypass = inner.settings.bypass.clone();
        drop(inner);
        let r = match (want, port) {
            (true, Some(p)) => self.sysproxy.enable_with(p, &bypass).map(|_| ()),
            _ => self.sysproxy.restore().map(|_| ()),
        };
        if let Err(e) = r {
            self.notice("error", format!("Could not change the {} setting", vpn_core::SYSTEM_PROXY), Some(format!("{e:#}")));
        }
    }

    pub async fn connect(self: &Arc<Self>, id: String, reopen: bool) -> Result<()> {
        self.connect_after(id, reopen, None).await
    }

    /// The user asked for a server while the connection is off, which ends the tries to bring it back.
    pub async fn user_connects(self: &Arc<Self>) {
        self.end_crash_tries();
        self.renew_patience();
        let inner = self.inner.lock().await;
        if inner.vpn.is_none() {
            self.may_take_over();
            self.note_off();
            self.keep_vpn.store(false, std::sync::atomic::Ordering::SeqCst);
            if !self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
                self.end_vpn_retry();
            }
        }
    }

    /// `after`: only if no other connect or disconnect came since that generation.
    async fn connect_after(self: &Arc<Self>, id: String, reopen: bool, after: Option<u64>) -> Result<()> {
        let (profile, current, sys, routing, probe, generation) = {
            let mut inner = self.inner.lock().await;
            if after.is_some_and(|g| self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != g) {
                bail!("Something else was asked for meanwhile");
            }
            inner.recover_failed_open = false;
            // A second pick during a connect isn't an error: it runs right after, and the latest pick wins.
            if inner.phase == ConnPhase::Connecting {
                if inner.target.as_deref() != Some(id.as_str()) {
                    inner.queued = Some(id);
                    inner.queued_reopen = false;
                }
                return Ok(());
            }
            let profile = inner.profiles.iter().find(|p| p.id == id).map(|p| inner.ready(p)).context("That server no longer exists")?;
            if vpn_core::chain::entry_of(&profile).is_some_and(|e| vpn_core::chain::is_dead_end(&e)) {
                bail!("{ENTRY_GONE}");
            }
            if let Some(country) = vpn_core::chain::missing_entry(&profile) {
                bail!("{}", vpn_core::xray::config::ConfigError::NoEntry(country.into()));
            }
            if let vpn_core::model::Protocol::OpenVpn { needs_auth, auth, .. } = &profile.protocol {
                if cfg!(target_os = "android") {
                    bail!("OpenVPN servers work in TunRay for Windows only");
                }
                if !inner.settings.vpn_mode || inner.vpn_service == "missing" {
                    bail!("OpenVPN servers work in VPN mode only. Turn on VPN mode to use this server.");
                }
                if *needs_auth && auth.is_none() {
                    bail!("This OpenVPN server needs a username and password");
                }
            }
            #[cfg(target_os = "android")]
            if vpn_core::android::tun().is_none() {
                bail!("The VPN is off, so there is nothing to connect");
            }
            // In VPN mode a proxy session is one kept after VPN mode failed to start, so picking it again tries again.
            let kept_fallback = inner.settings.vpn_mode && inner.vpn_service != "missing";
            if !reopen && !kept_fallback && inner.session.as_ref().is_some_and(|s| s.profile.id == id) {
                return Ok(());
            }
            inner.phase = ConnPhase::Connecting;
            *self.start_stage.lock().unwrap_or_else(|e| e.into_inner()) = None;
            inner.target = Some(id.clone());
            inner.switching_from = inner.session.as_ref().map(|s| s.profile.id.clone());
            let _ = self.hold_tests.send(true);
            // Bumped under the lock, like disconnect does, so whichever comes later always wins.
            let generation = self.conn_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            *self.connecting.lock().unwrap_or_else(|e| e.into_inner()) = CancellationToken::new();
            self.stop_warp_scan_for_connect();
            (profile, inner.session.take(), inner.want_system_proxy, inner.settings.routing.clone(), inner.settings.probe_url.clone(), generation)
        };
        let (vpn_mode, service) = {
            let inner = self.inner.lock().await;
            (inner.settings.vpn_mode, inner.vpn_service)
        };
        // Without the service (the portable build) VPN mode can't run, so the proxy connection is used.
        if vpn_mode && service == "missing" {
            self.notice("info", "VPN mode needs the installed version", Some("Connected with the app ports instead. Install TunRay to use VPN mode.".into()));
        }
        if vpn_mode && service != "missing" {
            let me = self.clone();
            self.spawn_connect(async move { me.connect_vpn(profile, current, routing, reopen, generation).await });
            return Ok(());
        }
        // Leaving VPN mode: the adapter goes first so the proxy session can take over.
        let vpn_was_on = self.inner.lock().await.vpn.take().is_some();
        if vpn_was_on {
            let _ = self.svc_call(vpn_svc::proto::Request::Stop).await;
        }
        let (local, mut tuning) = self.local_for(sys, current.is_some(), current.as_ref().and_then(|c| c.local.system_port)).await;
        // Connect the way the test reached it: around another VPN only when the server answered that way while
        // the VPN was on, otherwise through it.
        let direct = self.inner.lock().await.results.get(&profile.id).is_some_and(|r| r.direct_around_vpn);
        if direct {
            tuning.interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        }
        if self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
            // A disconnect or another pick came in while the adapter was looked up.
            if let Some(c) = current {
                c.stop().await;
            }
            return Ok(());
        }
        self.broadcast_state().await;
        let bin = match self.cores.active_binary() {
            Ok((_, b)) => b,
            Err(e) => {
                let mut inner = self.inner.lock().await;
                inner.session = current;
                inner.phase = if inner.session.is_some() { ConnPhase::On } else { ConnPhase::Off };
                inner.target = None;
                inner.switching_from = None;
                drop(inner);
                self.broadcast_state().await;
                bail!("The engine failed its integrity check: {e:#}");
            }
        };
        let me = self.clone();
        self.spawn_connect(async move {
            let had_session = current.is_some();
            // Around another VPN first. If its kill switch blocks the real adapter, go through it instead.
            let unbound = Tuning { interface: None, ..tuning.clone() };
            // A server that passed a test a few minutes ago goes live at once, in about 100 ms instead of a round of
            // handshakes. The check runs right after and undoes the switch if the server stopped answering.
            let fresh = me.fresh_result(&profile.id).await;
            let mut current = current;
            let mut early = None;
            let mut unverified_from: Option<Option<String>> = None;
            // A running core takes the new server and ports in place: apps keep their connections to the local ports
            // and see no gap. Without the service, connections to the old server can't be reset, so only the same
            // server moves that way.
            let mut swapped: Option<SwitchOutcome> = None;
            let in_place = !me.fresh_start.swap(false, std::sync::atomic::Ordering::SeqCst)
                && current
                    .as_ref()
                    .is_some_and(|c| vpn_core::xray::config::swappable(&c.profile) && vpn_core::xray::config::swappable(&profile) && (c.profile.id == profile.id || service != "missing"));
            if in_place && let Some(mut cur) = current.take() {
                let raced = me.proven(&profile.id);
                let tried = match (raced, fresh) {
                    (Some(ms), _) => Ok((ms, tuning.clone(), false)),
                    (None, Some(ms)) => Ok((ms, tuning.clone(), true)),
                    (None, None) => match connect::prove(&bin, &profile, &probe, &tuning).await {
                        Ok(ms) => Ok((ms, tuning.clone(), false)),
                        Err(_) if tuning.interface.is_some() => connect::prove(&bin, &profile, &probe, &unbound).await.map(|ms| (ms, unbound.clone(), false)),
                        Err(e) => Err(e),
                    },
                };
                match tried {
                    Err(error) => swapped = Some(SwitchOutcome::KeptCurrent { current: cur, error }),
                    Ok((ms, t, unchecked)) => {
                        let core = cur.handle();
                        let rules = core.rules();
                        let moved = cur.profile.id != profile.id || me.heal.swap(false, std::sync::atomic::Ordering::SeqCst);
                        let t0 = std::time::Instant::now();
                        match connect::swap(&core, &cur.profile, &profile, &local, &t).await {
                            Ok(()) => {
                                me.push_log("info", "app", format!("Changed the running connection in {} ms", t0.elapsed().as_millis()));
                                if unchecked {
                                    unverified_from = Some(Some(cur.profile.id.clone()));
                                }
                                cur.profile = profile.clone();
                                cur.local = local.clone();
                                cur.verified_ms = ms;
                                if moved {
                                    // Apps' connections through the old server are reset, so they reconnect through the new one.
                                    let me = me.clone();
                                    let old = vpn_core::xray::process::live_rules(&rules, "proxy");
                                    let new = vpn_core::xray::process::live_rules(&rules, "proxy~new");
                                    let local = local.clone();
                                    tokio::spawn(async move { me.reset_local(old, new, local).await });
                                }
                                swapped = Some(SwitchOutcome::Switched(cur));
                            }
                            Err(e) => {
                                me.push_log("warning", "app", format!("The running connection couldn't change in place, so it starts again: {e:#}"));
                                current = Some(cur);
                            }
                        }
                    }
                }
            }
            let same_core = matches!(swapped, Some(SwitchOutcome::Switched(_)));
            if swapped.is_none()
                && let Some(ms) = fresh
            {
                let prev = current.as_ref().map(|c| c.profile.id.clone());
                if let Some(c) = current.take() {
                    c.stop().await;
                }
                // The old core can take a moment to release the ports. Polling for them costs a few ms, where a start
                // that finds one taken costs a spare Xray process and a retry.
                for attempt in 0..4 {
                    ports_free(&local, std::time::Duration::from_millis(if attempt == 0 { 500 } else { 150 })).await;
                    if let Ok(s) = connect::start_on(&bin, &profile, local.clone(), &routing, &tuning, ms).await {
                        early = Some(s);
                        unverified_from = Some(prev);
                        break;
                    }
                }
            }
            let outcome = if let Some(o) = swapped {
                o
            } else if let Some(s) = early {
                SwitchOutcome::Switched(s)
            } else {
                match current {
                    Some(cur) => match connect::switch_on(&bin, cur, &profile, &probe, local.clone(), &routing, &tuning).await {
                        SwitchOutcome::KeptCurrent { current, .. } if tuning.interface.is_some() && me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation => {
                            connect::switch_on(&bin, current, &profile, &probe, local.clone(), &routing, &unbound).await
                        }
                        other => other,
                    },
                    None => match async {
                        let opened = match connect::open_on(&bin, &profile, &probe, local.clone(), &routing, &tuning).await {
                            Err(_) if tuning.interface.is_some() && me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation => {
                                connect::open_on(&bin, &profile, &probe, local.clone(), &routing, &unbound).await
                            }
                            r => r,
                        };
                        let Err(error) = opened else { return opened };
                        match me.way_past(&profile.id, generation, &format!("{error:#}")).await {
                            Some(way) => connect::open_on(&bin, &way, &probe, local.clone(), &routing, &unbound).await,
                            None => Err(error),
                        }
                    }
                    .await
                    {
                        Ok(s) => SwitchOutcome::Switched(s),
                        Err(error) => {
                            if me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
                                return;
                            }
                            let mut inner = me.inner.lock().await;
                            inner.phase = ConnPhase::Off;
                            inner.target = None;
                            inner.switching_from = None;
                            drop(inner);
                            me.push_log("error", "app", format!("Couldn't connect to {}: {error:#}", profile.name));
                            let why = with_known_reason(&profile, plain_error(&format!("{error:#}")));
                            let check = me.failure("connect_failed", profile.name.clone(), None, format!("Couldn't connect to {}", profile.name), why.clone(), false);
                            me.after_failed_connect(&profile, &why, check, me.picked_itself(generation));
                            me.scout_after_failed_connect(&profile, &format!("{error:#}"));
                            me.broadcast_state().await;
                            return;
                        }
                    },
                }
            };
            let outcome = match outcome {
                SwitchOutcome::KeptCurrent { current, error } => match me.way_past(&profile.id, generation, &format!("{error:#}")).await {
                    Some(way) => connect::switch_on(&bin, current, &way, &probe, local, &routing, &unbound).await,
                    None => SwitchOutcome::KeptCurrent { current, error },
                },
                o => o,
            };
            // Overtaken by a disconnect or another pick: stop what this connect holds and leave the state alone.
            if me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
                match outcome {
                    SwitchOutcome::Switched(s) => s.stop().await,
                    SwitchOutcome::KeptCurrent { current, .. } => current.stop().await,
                    SwitchOutcome::Lost { trial, .. } => trial.stop().await,
                }
                return;
            }
            // The old connection is gone and nothing took the phone's VPN over, so this counts as a failed connect.
            let outcome = match outcome {
                SwitchOutcome::Lost { trial, error } => {
                    trial.stop().await;
                    let mut inner = me.inner.lock().await;
                    inner.phase = ConnPhase::Off;
                    inner.target = None;
                    inner.switching_from = None;
                    drop(inner);
                    me.failure("connect_failed", profile.name.clone(), None, format!("Couldn't connect to {}", profile.name), plain_error(&format!("{error:#}")), true);
                    me.broadcast_state().await;
                    return;
                }
                o => o,
            };
            match outcome {
                SwitchOutcome::Switched(s) => {
                    let events = s.supervisor.events.subscribe();
                    let core = s.handle();
                    let name = s.profile.name.clone();
                    let ms = s.verified_ms;
                    let socks = s.socks_url();
                    {
                        let mut inner = me.inner.lock().await;
                        // Checked again under the lock: a disconnect may have slipped in after the check above.
                        if me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
                            drop(inner);
                            s.stop().await;
                            return;
                        }
                        inner.session = Some(s);
                        inner.phase = ConnPhase::On;
                        inner.target = None;
                        inner.switching_from = None;
                        if inner.since.is_none() || !had_session {
                            inner.since = Some(now_ms());
                        }
                        me.last_switch.store(now_ms(), std::sync::atomic::Ordering::SeqCst);
                        if inner.settings.last_server.as_deref() != Some(profile.id.as_str()) {
                            inner.settings.last_server = Some(profile.id.clone());
                            me.persist_later(&inner, &[RESULTS, SETTINGS]);
                        }
                        // An unchecked start keeps the test's time, so it can't keep itself fresh.
                        if unverified_from.is_none() {
                            record_connected(inner.results.entry(profile.id.clone()).or_default(), ms, false);
                            inner.learned(&profile.id, udp::Seen::Worked);
                        }
                    }
                    if !same_core {
                        me.watch_session(events, core);
                    }
                    me.apply_system_proxy().await;
                    // Rules changed while this connect ran.
                    if me.inner.lock().await.settings.routing != routing {
                        me.routing_kick.notify_one();
                    }
                    if !reopen {
                        let shown = shown_ms(&me.inner.lock().await.results, &profile.id, ms);
                        let detail = if unverified_from.is_some() || shown != ms { format!("{shown} ms in the last test") } else { format!("Verified in {ms} ms") };
                        me.notice("success", format!("Connected to {name}"), Some(detail));
                    }
                    if let Some(prev) = unverified_from {
                        let me = me.clone();
                        tokio::spawn(async move { me.check_unverified(profile, socks, probe, prev, generation).await });
                    }
                }
                SwitchOutcome::Lost { .. } => unreachable!("handled above"),
                SwitchOutcome::KeptCurrent { current, error } => {
                    let back = current.profile.name.clone();
                    {
                        let mut inner = me.inner.lock().await;
                        inner.recover_failed_open = true;
                        inner.session = Some(current);
                        inner.phase = ConnPhase::On;
                        inner.target = None;
                        inner.switching_from = None;
                    }
                    if me.inner.lock().await.settings.routing != routing {
                        me.routing_kick.notify_one();
                    }
                    me.push_log("error", "app", format!("Couldn't switch to {}: {error:#}", profile.name));
                    me.failure(
                        "switch_failed",
                        profile.name.clone(),
                        Some(back.clone()),
                        format!("{} didn't answer", profile.name),
                        format!("Still connected through {back}. {}", with_known_reason(&profile, plain_error(&format!("{error:#}")))),
                        false,
                    );
                }
            }
            me.broadcast_state().await;
        });
        Ok(())
    }

    /// The latency of a passed test from the last few minutes, which lets a connect go live before its check.
    /// Never during a recovery: the server just stopped answering, so an unchecked start would report it reconnected
    /// and skip the other servers, then drop when the check after it fails.
    /// Nor for a server whose connections fail at random, since a passed test says little about the next one.
    async fn fresh_result(&self, id: &str) -> Option<u32> {
        if self.recovering.load(std::sync::atomic::Ordering::SeqCst) {
            return None;
        }
        let inner = self.inner.lock().await;
        if inner.profiles.iter().any(|p| p.id == id && vpn_core::warp::needs_redial(&inner.with_entry(p))) {
            return None;
        }
        let openvpn = inner.profiles.iter().any(|p| p.id == id && matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }));
        inner.results.get(id).and_then(|r| fresh_ms(r, now_ms(), openvpn))
    }

    /// The check after an unchecked start. A pass refreshes the result. A miss brings back the previous server
    /// (checked as usual), or disconnects if there was none.
    async fn check_unverified(self: &Arc<Self>, profile: Profile, socks: String, probe: String, prev: Option<String>, generation: u64) {
        let moves = self.net_moves.load(std::sync::atomic::Ordering::SeqCst);
        let r = connect::verify_retry(&socks, &probe, 3, connect::verify_timeout(&profile)).await;
        let mut inner = self.inner.lock().await;
        let current = self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation && inner.session.as_ref().is_some_and(|s| s.profile.id == profile.id);
        if !current {
            return;
        }
        match r {
            Ok(ms) => {
                record_connected(inner.results.entry(profile.id.clone()).or_default(), ms, false);
                inner.learned(&profile.id, udp::Seen::Worked);
                if let Some(s) = inner.session.as_mut() {
                    s.verified_ms = ms;
                }
                drop(inner);
                self.broadcast_state().await;
            }
            // The network went, which says nothing about the server. The check after a network change takes over.
            Err(_) if self.recovering.load(std::sync::atomic::Ordering::SeqCst) || self.net_moves.load(std::sync::atomic::Ordering::SeqCst) != moves => {}
            Err(error) => {
                let why = plain_error(&format!("{error:#}"));
                let back = prev.filter(|p| *p != profile.id).and_then(|p| inner.profiles.iter().find(|x| x.id == p).map(|x| (x.id.clone(), x.name.clone())));
                let e = inner.results.entry(profile.id.clone()).or_default();
                e.real = Some(LastResult::Failed { reason: why.clone() });
                e.tested_at = Some(now_ms());
                inner.learned(&profile.id, udp::Seen::Failed);
                drop(inner);
                self.push_log("error", "app", format!("{} didn't answer after connecting: {error:#}", profile.name));
                match back {
                    Some((id, name)) => {
                        self.failure("switch_failed", profile.name.clone(), Some(name.clone()), format!("{} didn't answer", profile.name), format!("Back on {name}. {why}"), false);
                        // Through the queue, which runs it like any pick and keeps this task out of connect's own.
                        self.queue(id).await;
                    }
                    None => {
                        let auto = self.picked_itself(generation);
                        self.end_connection(false).await;
                        self.scout_after_failed_connect(&profile, &why);
                        let check = self.failure("connect_failed", profile.name.clone(), None, format!("Couldn't connect to {}", profile.name), why.clone(), false);
                        self.after_failed_connect(&profile, &why, check, auto);
                    }
                }
            }
        }
    }

    /// Queues `id` once `check` (a direct check of the network) has finished, so the check doesn't run through the
    /// tunnel that connect brings up. Dropped if another connect or a disconnect came first.
    async fn queue_after(self: &Arc<Self>, check: Option<tokio::task::JoinHandle<crate::diagnose::Diagnosis>>, id: String) {
        let Some(check) = check else { return self.queue(id).await };
        let me = self.clone();
        let asked = self.conn_gen.load(std::sync::atomic::Ordering::SeqCst);
        tokio::spawn(async move {
            let _ = check.await;
            let idle = me.inner.lock().await.phase == ConnPhase::Off;
            if idle && me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == asked {
                me.queue(id).await;
            }
        });
    }

    async fn queue(&self, id: String) {
        let mut inner = self.inner.lock().await;
        inner.queued = Some(id);
        inner.queued_reopen = false;
        drop(inner);
        self.queue_kick.notify_one();
    }

    /// The phone's VPN interface was opened again, so the live server moves to a new core that carries it.
    #[cfg(target_os = "android")]
    pub async fn reopen(self: &Arc<Self>) -> Result<()> {
        let Some(p) = self.live_profile().await else { return Ok(()) };
        self.fresh_start.store(true, std::sync::atomic::Ordering::SeqCst);
        self.connect(p.id, true).await
    }

    pub async fn disconnect(self: &Arc<Self>) -> Result<()> {
        // Before the generation changes in there, so whoever sees the old count has an older generation too.
        self.stops.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.end_crash_tries();
        self.renew_patience();
        self.no_take_over();
        self.end_connection(false).await;
        Ok(())
    }

    fn stops(&self) -> u64 {
        self.stops.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// `gives_up`: TunRay ends it, not the user, so the kill switch goes on blocking. Returns the connect generation it
    /// left behind.
    async fn end_connection(self: &Arc<Self>, gives_up: bool) -> u64 {
        if let Ok(mut h) = self.health.lock() {
            h.clear();
        }
        self.server_answers();
        let (session, generation) = {
            let mut inner = self.inner.lock().await;
            // Overtakes any connect still running, so it can't turn the connection back on, and ends it at once: its
            // half-started cores are dropped, which stops them.
            let generation = self.conn_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            self.connecting.lock().unwrap_or_else(|e| e.into_inner()).cancel();
            self.live_under_block.store(false, std::sync::atomic::Ordering::SeqCst);
            self.keep_vpn.store(false, std::sync::atomic::Ordering::SeqCst);
            self.note_off();
            self.end_vpn_retry();
            let _ = self.hold_tests.send(false);
            inner.phase = ConnPhase::Off;
            inner.target = None;
            inner.switching_from = None;
            inner.since = None;
            inner.queued = None;
            inner.queued_reopen = false;
            inner.vpn.take().map(|_| ()).into_iter().for_each(drop);
            self.end_connected_work(&inner);
            (inner.session.take(), generation)
        };
        // The window shows "off" first. Then the Windows proxy, the service's session and the local core all stop at once.
        self.broadcast_state().await;
        let _ = self.sysproxy.restore();
        let had_session = session.is_some() || self.blocked.load(std::sync::atomic::Ordering::SeqCst);
        let local = async {
            if let Some(s) = session {
                s.stop().await;
            }
        };
        let service = async { if gives_up { self.end_left_session().await } else { self.svc_stop().await } };
        let (svc, ()) = tokio::join!(service, local);
        if let Err(e) = svc {
            tracing::debug!("the service wasn't asked to stop: {e:#}");
        }
        if had_session && !gives_up {
            // On the phone the VPN interface may still be up and holding traffic.
            self.notice("info", "Disconnected", (!cfg!(target_os = "android")).then(|| "Traffic now goes out directly".into()));
        }
        generation
    }

    pub async fn set_system_proxy(self: &Arc<Self>, enabled: bool) -> Result<()> {
        let live = {
            let mut inner = self.inner.lock().await;
            inner.want_system_proxy = enabled;
            self.persist_later(&inner, &[SETTINGS]);
            inner.session.as_ref().map(|s| (s.profile.id.clone(), s.local.system_port.is_some()))
        };
        match live {
            Some((_, has_port)) if enabled && !has_port => self.refresh_core(false).await,
            _ => self.apply_system_proxy().await,
        }
        self.broadcast_state().await;
        Ok(())
    }

    async fn on_core_line(self: &Arc<Self>, line: String) {
        // Every lookup on the phone passes through Xray's own DNS, which logs each one twice as traffic.
        if cfg!(target_os = "android") && (line.contains("[dns-internal ") || line.contains(">> dns-out]") || line.contains("-> dns-out]")) {
            return;
        }
        let Some((network, mut host, port, inbound, mut outbound)) = parse_access(&line) else {
            if let Some((name, ips)) = parse_dns(&line) {
                if let Ok(mut names) = self.names.lock() {
                    if names.len() + ips.len() > MAX_NAMES {
                        names.clear();
                    }
                    names.extend(ips.into_iter().map(|ip| (ip, name.clone())));
                }
                return;
            }
            if process_unknown(&line) {
                let mut last = self.process_unknown_at.lock().unwrap_or_else(|e| e.into_inner());
                if !keep_repeated(&mut last, now_ms(), PROCESS_UNKNOWN_EVERY_MS) {
                    return;
                }
            }
            self.push_log(log_level(&line), "xray", line);
            return;
        };
        // The engine's own requests to the core's API.
        if inbound == vpn_core::xray::config::CTL_TAG {
            return;
        }
        if let Ok(ip) = host.parse::<std::net::IpAddr>()
            && let Some(name) = self.names.lock().ok().and_then(|n| n.get(&ip).cloned())
        {
            host = name;
        }
        // A core that moved to another server has it under "proxy~2" and so on.
        if let Some((tag, _)) = outbound.split_once('~') {
            outbound = tag.to_string();
        }
        if network == "tcp"
            && let Some(src) = access_source(&line).filter(|s| s.ip().is_loopback())
            && let Ok(mut flows) = self.flows.lock()
        {
            let now = now_ms();
            if flows.len() >= MAX_FLOWS {
                flows.retain(|_, f| now.saturating_sub(f.at) < 10 * 60 * 1000);
                if flows.len() >= MAX_FLOWS {
                    flows.clear();
                }
            }
            flows.insert(src.port(), LocalFlow { host: host.clone(), port, inbound: inbound.clone(), at: now });
        }
        let (rule, own_hosts) = {
            let inner = self.inner.lock().await;
            let host_of = |u: &str| url::Url::parse(u).ok().and_then(|u| u.host_str().map(str::to_lowercase));
            let own = [host_of(&inner.settings.probe_url), host_of(&tester::speed_url(&inner.settings.speed_url, 1)), Some(vpn_core::warp::TRACE_HOST.to_string())];
            (inner.settings.routing.matching(&host).map(|r| r.matcher.clone()), own)
        };
        // The engine's own reachability checks and speed tests go through the SOCKS port. They aren't the user's traffic.
        if inbound == "in-socks" && own_hosts.iter().any(|h| h.as_deref() == Some(host.as_str())) {
            return;
        }
        let now = now_ms();
        if let Ok(mut guard) = self.activity.lock() {
            let (map, dirty) = &mut *guard;
            let e = map.entry(host.clone()).or_insert_with(|| ActivityEntry {
                host: host.clone(),
                port,
                network: network.clone(),
                inbound: inbound.clone(),
                outbound: outbound.clone(),
                count: 0,
                first: now,
                last: now,
                rule: None,
            });
            e.count += 1;
            e.last = now;
            e.port = port;
            e.network = network;
            e.inbound = inbound;
            e.outbound = outbound;
            e.rule = rule;
            dirty.insert(host);
            if map.len() > MAX_HOSTS
                && let Some(oldest) = map.values().min_by_key(|e| e.last).map(|e| e.host.clone())
            {
                map.remove(&oldest);
            }
        }
    }

    /// Asks the test address through the live connection. None when there's no connection.
    async fn ask_live(&self, timeout: std::time::Duration) -> Option<Option<u32>> {
        let (url, probe, vpn) = {
            let inner = self.inner.lock().await;
            let on = inner.phase == ConnPhase::On;
            (inner.session.as_ref().filter(|_| on).map(|s| s.socks_url()), inner.settings.probe_url.clone(), on && inner.vpn.is_some())
        };
        if !vpn && url.is_none() {
            return None;
        }
        Some(match url {
            Some(url) if !vpn => connect::verify_through(&url, &probe, timeout).await.ok(),
            _ => tokio::time::timeout(timeout, direct_probe(&probe)).await.ok().flatten(),
        })
    }

    async fn probe_once(&self) -> Option<Option<u32>> {
        let ms = self.ask_live(std::time::Duration::from_secs(6)).await?;
        let point = HealthPoint { at: now_ms(), ms };
        if let Ok(mut h) = self.health.lock() {
            if h.len() >= MAX_HEALTH {
                h.pop_front();
            }
            h.push_back(point.clone());
        }
        let _ = self.events.send(Event::Health { point });
        Some(ms)
    }

    async fn connect_wait(self: &Arc<Self>, id: String, reopen: bool) -> bool {
        self.connect_wait_after(id, reopen, None).await
    }

    async fn connect_wait_after(self: &Arc<Self>, id: String, reopen: bool, after: Option<u64>) -> bool {
        if self.connect_after(id.clone(), reopen, after).await.is_err() {
            return false;
        }
        // Connects end by themselves. OpenVPN and VPN mode can take longer than half a minute.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
        while std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::Connecting {
                let live = inner.session.as_ref().map(|s| &s.profile.id).or(inner.vpn.as_ref().map(|v| &v.0.id));
                return inner.phase == ConnPhase::On && live == Some(&id) && !inner.recover_failed_open;
            }
        }
        false
    }

    /// After a missed health check or a stall in the traffic: tests the live server's whole group and moves to its
    /// fastest answer, or to another group's when none of the group answers for a while. `stall` says the traffic noticed it, which
    /// a pass then holds off for a while.
    async fn after_miss(self: &Arc<Self>, reason: &'static str, stall: bool) {
        use std::sync::atomic::Ordering::SeqCst;
        if self.held_up.load(SeqCst) || !self.inner.lock().await.settings.auto_switch {
            return;
        }
        let stops = self.stops();
        match self.failover(reason, stall).await {
            Failover::Busy => {}
            Failover::Down if self.stops() != stops => {}
            Failover::Healthy => {
                self.server_answers();
                self.misses.store(0, SeqCst);
                self.tried.lock().map(|mut t| t.clear()).ok();
                if stall && let Ok(mut s) = self.stall.lock() {
                    s.hold(std::time::Instant::now(), std::time::Duration::from_secs(30));
                }
            }
            Failover::Moved => {
                self.server_answers();
                self.misses.store(0, SeqCst);
                self.tried.lock().map(|mut t| t.clear()).ok();
            }
            Failover::Down if self.move_over_dns(reason).await => {
                self.misses.store(0, SeqCst);
                self.tried.lock().map(|mut t| t.clear()).ok();
            }
            Failover::Down => {
                self.server_is_silent().await;
                // The health check comes back every 10 s, then every 30 s, each round with servers not tried yet, and
                // the traffic watch waits a little longer each time before it asks again.
                let n = self.misses.fetch_add(1, SeqCst) + 1;
                if let Ok(mut s) = self.stall.lock() {
                    s.hold(std::time::Instant::now(), std::time::Duration::from_secs((5 * u64::from(n)).min(30)));
                }
                let name = self.live_profile().await.map(|p| p.name).unwrap_or_else(|| "the server".into());
                if n == 1 {
                    let detail = match self.left_out.load(SeqCst) {
                        0 => "No other server answered either. The app keeps checking, and switches as soon as one does.".to_string(),
                        n => format!("No server that fits your switching rules answered. They leave out {n} that worked. The app keeps checking."),
                    };
                    self.failure("server_down", name, None, "Your server isn't answering".into(), detail, true);
                    self.scout_rescue();
                }
            }
        }
    }

    async fn live_profile(&self) -> Option<Profile> {
        let inner = self.inner.lock().await;
        if inner.phase != ConnPhase::On {
            return None;
        }
        inner.session.as_ref().map(|s| s.profile.clone()).or_else(|| inner.vpn.as_ref().map(|v| v.0.clone()))
    }

    async fn failover(self: &Arc<Self>, reason: &'static str, stall: bool) -> Failover {
        use std::sync::atomic::Ordering::SeqCst;
        if self.rescuing.load(SeqCst) || self.recovering.swap(true, SeqCst) {
            return Failover::Busy;
        }
        let r = self.race(reason, stall, false).await;
        self.recovering.store(false, SeqCst);
        r
    }

    /// `leave`: the live server works, but the switching rules don't allow it, so only another one will do.
    async fn race(self: &Arc<Self>, reason: &'static str, stall: bool, leave: bool) -> Failover {
        use std::time::{Duration, Instant};
        let Some(current) = self.live_profile().await else { return Failover::Busy };
        let (racers, vpn, probe, shaped, judge, barred, country) = {
            let inner = self.inner.lock().await;
            let judge = self.judge(&inner, Some(&current));
            let (allowed, barred) = self.allowed(&inner, &judge, &current.id);
            let needs = |p: &Profile| udp::needs_udp(&inner.ready(p));
            let udp = crate::resilience::Udp { needs: &needs, gone: inner.udp_gone() };
            let racers = match self.tried.lock() {
                Ok(mut tried) => crate::resilience::next_racers(&current, &allowed, &last_tests(&inner.results), &mut tried, &udp, FAILOVER_RACERS),
                Err(_) => Default::default(),
            };
            (racers, inner.vpn.is_some(), inner.settings.probe_url.clone(), shaping(&inner.settings), judge, barred, self.country_url(&inner))
        };
        self.left_out.store(barred, std::sync::atomic::Ordering::SeqCst);
        let recent: Vec<u32> = self.health.lock().map(|h| h.iter().rev().filter_map(|p| p.ms).take(5).collect()).unwrap_or_default();
        // Apps already got nothing back for a while when the traffic shows a stall, so the live server gets less time.
        let grace = crate::resilience::grace(&recent);
        let grace = if stall { grace.min(std::time::Duration::from_millis(2500)) } else { grace };
        let started = Instant::now();
        let mut live = Box::pin(self.ask_live(Duration::from_secs(6)));
        let mut live_done = leave;
        // The live server gets half its grace before anything else is tried, or none after a stall.
        tokio::select! {
            r = &mut live, if !leave => match r {
                Some(None) => live_done = true,
                _ => return Failover::Healthy,
            },
            () = tokio::time::sleep(if stall || leave { Duration::ZERO } else { grace / 2 }) => {}
        }
        let Ok((_, bin)) = self.cores.active_binary() else { return Failover::Down };
        if racers.left_out > 0 {
            self.push_log("info", "app", format!("{} servers of {}'s group wait for the next try, as one try tests {FAILOVER_RACERS} at most", racers.left_out, current.name));
        }
        // The live server is tested too, from a fresh connection, unless that was already tried a moment ago.
        let healed_lately = !racers.group.is_empty() && self.healed_at.lock().ok().and_then(|g| *g).is_some_and(|t| t.elapsed() < Duration::from_secs(60));
        let mut group_ids: std::collections::HashSet<String> = racers.group.iter().map(|p| p.id.clone()).collect();
        let mut by_id: HashMap<String, Profile> = racers.group.iter().chain(&racers.away).map(|p| (p.id.clone(), p.clone())).collect();
        let (mut group_tests, away_tests): (Vec<Profile>, Vec<Profile>) = {
            let inner = self.inner.lock().await;
            let ready = |list: &[Profile]| list.iter().map(|p| inner.ready(&self.pinned(p))).collect();
            (ready(&racers.group), ready(&racers.away))
        };
        if !healed_lately && !leave {
            group_tests.push(self.pinned(&current));
            group_ids.insert(current.id.clone());
            by_id.insert(current.id.clone(), current.clone());
        }
        // Through its entry server too, or directly when it goes through it now.
        let other_way = if leave { None } else { self.inner.lock().await.other_way(&self.pinned(&current)) };
        if let Some(p) = &other_way {
            group_tests.push(p.clone());
            group_ids.insert(p.id.clone());
            by_id.insert(p.id.clone(), p.clone());
        }
        let mut as_it_goes = false;
        if group_tests.is_empty() && away_tests.is_empty() {
            if leave {
                return Failover::Down;
            }
            return if live.await.is_some_and(|r| r.is_some()) { Failover::Healthy } else { Failover::Down };
        }
        let interface = if vpn { self.outside_adapter().await } else { None };
        // Other groups' servers are tested at the same time, so a group that is down as a whole costs no second wait.
        // Their answers are only used once every try of the group failed.
        let opts = TestOptions {
            concurrency: 1,
            timeout: crate::resilience::TRY_TIMEOUT,
            probe_url: probe,
            interface,
            hold: None,
            shaping: shaped,
            lookups: vpn,
            flow: None,
            country,
            eager: false,
            shared: None,
            heard: None,
        };
        let mut refused = std::collections::HashSet::<String>::new();
        let cancel = CancellationToken::new();
        let _stop = cancel.clone().drop_guard();
        // A result with the number of its try, or None once that try is over.
        let (tx, mut rx) = mpsc::unbounded_channel::<(usize, Option<tester::TestResult>)>();
        let mut pending: Vec<std::collections::HashSet<String>> = Vec::new();
        let first_try = Instant::now();
        let (mut in_group, mut elsewhere) = (Vec::<(Profile, u32)>::new(), Vec::<(Profile, u32)>::new());
        let (mut group_first, mut away_first): (Option<Instant>, Option<Instant>) = (None, None);
        loop {
            let patient = first_try.elapsed() < crate::resilience::GROUP_PATIENCE;
            if group_first.is_none() && patient && first_try.elapsed() >= crate::resilience::TRY_EVERY * pending.len() as u32 {
                let n = pending.len();
                let mut tests = group_tests.clone();
                if away_first.is_none() {
                    tests.extend(away_tests.iter().cloned());
                }
                pending.push(tests.iter().map(|p| p.id.clone()).collect());
                let (bin, opts, cancel, tx) = (bin.clone(), TestOptions { concurrency: tests.len().max(1), ..opts.clone() }, cancel.clone(), tx.clone());
                tokio::spawn(async move {
                    let _ = tester::real_delay_all(&bin, &tests, &opts, &cancel, |r| drop(tx.send((n, Some(r.clone()))))).await;
                    let _ = tx.send((n, None));
                });
                // The live connection may have come back too.
                if live_done && !leave {
                    live = Box::pin(self.ask_live(Duration::from_secs(4)));
                    live_done = false;
                }
            }
            tokio::select! {
                r = &mut live, if !live_done => match r {
                    Some(None) => live_done = true,
                    _ => return Failover::Healthy,
                },
                Some((n, r)) = rx.recv() => match r {
                    Some(t) => {
                        self.learn_tested(&t).await;
                        if pending[n].remove(&t.id)
                            && let Outcome::Ok { ms } = t.outcome
                            && let Some(p) = by_id.get(&t.id)
                        {
                            let own = p.id == current.id || entries::tested_other_way(&p.id) == Some(&current.id);
                            as_it_goes |= p.id == current.id;
                            if !own && !judge.passes(p, t.country.as_deref()) {
                                if refused.insert(p.id.clone()) {
                                    self.left_out.store(barred + refused.len(), std::sync::atomic::Ordering::SeqCst);
                                    self.push_log("info", "app", format!("{} answered, but the switching rules leave it out ({})", p.name, t.country.as_deref().unwrap_or("its country couldn't be read")));
                                }
                                continue;
                            }
                            let (answers, first) = if group_ids.contains(&t.id) { (&mut in_group, &mut group_first) } else { (&mut elsewhere, &mut away_first) };
                            match answers.iter_mut().find(|(a, _)| a.id == p.id) {
                                Some((_, best)) => *best = ms.min(*best),
                                None => answers.push((p.clone(), ms)),
                            }
                            first.get_or_insert_with(Instant::now);
                        }
                    },
                    None => pending[n].clear(),
                },
                () = tokio::time::sleep(Duration::from_millis(100)) => {}
            }
            if !live_done && started.elapsed() < grace {
                continue;
            }
            let patient = first_try.elapsed() < crate::resilience::GROUP_PATIENCE;
            let round = |group: bool, first: Option<Instant>| {
                let tests = if group { &group_tests } else { &away_tests };
                let waiting = pending.iter().flatten().filter(|id| group_ids.contains(*id) == group).count();
                crate::resilience::Round {
                    // Once the group had its time, tries still running don't hold another group's answer back.
                    pending: if group && !patient && first.is_none() && away_first.is_some() { 0 } else { waiting },
                    first_answer: first.map(|t| t.elapsed()),
                    retry: patient && first.is_none() && !tests.is_empty(),
                }
            };
            let answers = match crate::resilience::step(round(true, group_first), round(false, away_first)) {
                crate::resilience::Step::Wait => continue,
                crate::resilience::Step::Group => &in_group,
                crate::resilience::Step::Away => {
                    self.push_log("info", "app", format!("No server of {}'s group answered, so TunRay takes the best of another group", current.name));
                    &elsewhere
                }
                crate::resilience::Step::Down if live_done => return Failover::Down,
                crate::resilience::Step::Down => continue,
            };
            // Its own server answering from a fresh connection wins: only the live one got stuck, and the exit stays.
            if let Some((next, ms)) = answers.iter().find(|(p, _)| other_way.as_ref().is_some_and(|o| o.id == p.id)).filter(|_| !as_it_goes) {
                self.set_split(&current, entries::way_of(next)).await;
                return self.move_to(&current, &current, *ms, reason, leave).await;
            }
            if let Some((next, ms)) = crate::resilience::best_answer(&current, answers) {
                return self.move_to(&current, next, *ms, reason, leave).await;
            }
        }
    }

    async fn move_to(self: &Arc<Self>, from: &Profile, to: &Profile, ms: u32, reason: &str, leave: bool) -> Failover {
        let same = from.id == to.id;
        if let Ok(mut p) = self.proven.lock() {
            *p = Some((to.id.clone(), ms, std::time::Instant::now()));
        }
        if same {
            self.heal.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Ok(mut h) = self.healed_at.lock() {
                *h = Some(std::time::Instant::now());
            }
        }
        // The user may have picked another server or disconnected meanwhile.
        if self.live_profile().await.is_none_or(|p| p.id != from.id) {
            return Failover::Busy;
        }
        let t0 = std::time::Instant::now();
        if !self.connect_wait(to.id.clone(), true).await {
            self.push_log("warning", "app", format!("Moving from {} to {} didn't work", from.name, to.name));
            return Failover::Down;
        }
        let took = t0.elapsed().as_millis();
        self.note_auto(Some(from), &to.id);
        if leave {
            self.follow_home(from, to);
            self.notice("info", format!("Switched to {}", to.name), Some(format!("{} doesn't fit your switching rules", from.name)));
        } else if same {
            self.push_log("info", "app", format!("{} got stuck {reason}, so its connection started afresh in {took} ms", from.name));
        } else {
            {
                let mut inner = self.inner.lock().await;
                let e = inner.results.entry(from.id.clone()).or_default();
                e.real = Some(LastResult::Failed { reason: "It stopped answering".into() });
                e.tested_at = Some(now_ms());
                inner.learned(&from.id, udp::Seen::Dropped);
            }
            self.push_log("warning", "app", format!("{} stopped answering {reason}, so TunRay moved to {} in {took} ms", from.name, to.name));
            self.note_recovery_move(from, to);
            self.notice("warning", format!("Switched to {}", to.name), Some(format!("{} stopped answering {reason}", from.name)));
        }
        Failover::Moved
    }

    /// Looks the likely stand-ins' addresses up while lookups through the connection work, so a switch away from a
    /// server that stopped answering doesn't depend on them. VPN mode only, at most every 5 minutes.
    async fn remember_addresses(self: &Arc<Self>) {
        if self.addrs_at.lock().ok().and_then(|g| *g).is_some_and(|t| t.elapsed() < std::time::Duration::from_secs(300)) {
            return;
        }
        if let Ok(mut g) = self.addrs_at.lock() {
            *g = Some(std::time::Instant::now());
        }
        let Some(current) = self.live_profile().await else { return };
        let racers = {
            let inner = self.inner.lock().await;
            let allowed = self.allowed(&inner, &self.judge(&inner, Some(&current)), &current.id).0;
            let needs = |p: &Profile| udp::needs_udp(&inner.ready(p));
            let udp = crate::resilience::Udp { needs: &needs, gone: inner.udp_gone() };
            crate::resilience::next_racers(&current, &allowed, &last_tests(&inner.results), &mut Default::default(), &udp, FAILOVER_RACERS)
        };
        // Half the names at most go to the group, so other groups' servers can still be reached when it's down as a whole.
        let max = vpn_svc::proto::MAX_LOOKUP_NAMES;
        let mut names: Vec<String> = Vec::new();
        let mut add = |list: &[Profile], upto: usize| {
            for p in list {
                if names.len() < upto && p.address.parse::<std::net::IpAddr>().is_err() && !names.contains(&p.address) {
                    names.push(p.address.clone());
                }
            }
        };
        add(std::slice::from_ref(&current), max);
        add(&racers.group, max / 2);
        add(&racers.away, max);
        add(&racers.group, max);
        if names.is_empty() {
            return;
        }
        let Ok(v) = self.svc_call(vpn_svc::proto::Request::Lookup { names }).await else { return };
        let found: HashMap<String, std::net::IpAddr> = v["found"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, ips)| {
                let ips: Vec<std::net::IpAddr> = ips.as_array()?.iter().filter_map(|ip| ip.as_str()?.parse().ok()).collect();
                Some((name.clone(), *ips.iter().find(|ip| ip.is_ipv4()).or(ips.first())?))
            })
            .collect();
        if let Ok(mut a) = self.addrs.lock() {
            a.extend(found);
        }
    }

    /// After sleep or a network change: tests the group like any other recovery, and another group's server only takes
    /// over when none of it answers. When nothing does, or with switching off, the live server is connected again.
    /// The current session stays up until a replacement passes its check.
    async fn recover_connection(self: &Arc<Self>, reason: &'static str) {
        if self.held_up.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        // A scan for a WARP connection that works runs because nothing answered. Its servers are tried after it.
        if self.rescuing.load(std::sync::atomic::Ordering::SeqCst) || self.recovering.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let stops = self.stops();
        // After sleep or a network change, the core starts afresh, so it binds to the network as it is now.
        self.fresh_start.store(true, std::sync::atomic::Ordering::SeqCst);
        let (live, auto) = {
            let inner = self.inner.lock().await;
            let live = inner.session.as_ref().map(|s| &s.profile).or_else(|| inner.vpn.as_ref().map(|v| &v.0)).map(|p| (p.id.clone(), p.name.clone()));
            // It was on before the network went, even if that was too short to finish its checks.
            if inner.vpn.is_some() && !inner.settings.kill_switch {
                self.keep_vpn.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            (live, inner.settings.auto_switch)
        };
        if let Some((current, name)) = live {
            self.push_log("warning", "app", format!("{name} stopped answering {reason}; trying to recover"));
            let mut recovered = false;
            if auto {
                match self.race(reason, false, false).await {
                    Failover::Healthy => {
                        self.fresh_start.store(false, std::sync::atomic::Ordering::SeqCst);
                        recovered = true;
                    }
                    Failover::Moved | Failover::Busy => recovered = true,
                    Failover::Down => recovered = self.move_over_dns(reason).await,
                }
            }
            let generation = self.conn_gen.load(std::sync::atomic::Ordering::SeqCst);
            if !recovered && self.stops() == stops && self.connect_wait_after(current, true, Some(generation)).await {
                self.notice("info", "Reconnected", Some(format!("{name} answers again {reason}")));
                recovered = true;
            }
            let stopped = self.stops() != stops;
            // A session the service kept stays dead for a while, and one message about that is enough.
            let told = !recovered && self.inner.lock().await.vpn.is_some() && self.misses.fetch_add(1, std::sync::atomic::Ordering::SeqCst) > 0;
            // VPN mode that went off has its own message.
            if !recovered && !stopped && !told && !self.retrying() {
                self.failure("server_down", name, None, "Your server isn't answering".into(), "The app keeps checking every 30 seconds. Check your network, or pick another server.".into(), true);
            }
            if recovered {
                self.server_answers();
            } else if !stopped {
                self.server_is_silent().await;
                self.scout_rescue();
            }
        }
        self.recovering.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Once a second: push activity, check the connection every 30 s, and notice sleep and network changes.
    pub fn start_background(self: &Arc<Self>) {
        // Have Xray processes ready before the first connect or test.
        // A phone keeps none waiting, so there the check of Xray's file only has to be done before it's needed.
        if cfg!(target_os = "android") {
            let me = self.clone();
            tokio::task::spawn_blocking(move || me.cores.active_binary().map(|_| ()));
        } else if let Ok((_, bin)) = self.cores.active_binary() {
            vpn_core::xray::process::prewarm(&bin);
        }
        let q = self.clone();
        tokio::spawn(async move {
            loop {
                q.queue_kick.notified().await;
                let next = {
                    let mut inner = q.inner.lock().await;
                    if inner.phase == ConnPhase::Connecting { None } else { inner.queued.take().map(|id| (id, std::mem::take(&mut inner.queued_reopen))) }
                };
                if let Some((id, reopen)) = next {
                    let _ = q.connect(id, reopen).await;
                }
            }
        });
        let r = self.clone();
        tokio::spawn(async move {
            loop {
                r.routing_kick.notified().await;
                r.apply_routing().await;
            }
        });
        let me = self.clone();
        tokio::spawn(async move {
            use std::time::{Duration, Instant};
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            let mut last_tick = crate::resilience::wall_clock();
            let mut next_health = Instant::now() + HEALTH_EVERY;
            let mut next_net = Instant::now();
            let mut net_sig: Option<String> = None;
            let mut newcomers = give_way::Newcomers::default();
            let mut misses = 0u32;
            let mut trigger: Option<&'static str> = None;
            let mut next_subs = Instant::now() + Duration::from_secs(20);
            let mut next_retest = Instant::now() + Duration::from_secs(30);
            let mut next_scout = Instant::now() + Duration::from_secs(15);
            let launch = me.clone();
            tokio::spawn(async move { launch.start_up().await });
            loop {
                tick.tick().await;
                let changed: Vec<ActivityEntry> = match me.activity.lock() {
                    Ok(mut g) => {
                        let (map, dirty) = &mut *g;
                        dirty.drain().filter_map(|h| map.get(&h).cloned()).collect()
                    }
                    Err(_) => Vec::new(),
                };
                if !changed.is_empty() {
                    let _ = me.events.send(Event::Activity { entries: changed });
                }
                let t = me.clone();
                tokio::spawn(async move { t.tick_traffic().await });
                me.watch_exit().await;
                me.watch_home().await;
                me.watch_countries().await;

                let now = Instant::now();
                let clock = crate::resilience::wall_clock();
                if crate::resilience::slept(clock.saturating_sub(last_tick)) {
                    me.renew_patience();
                    me.push_log(
                        "info",
                        "app",
                        if cfg!(target_os = "android") { "The phone woke up, so TunRay is checking the connection" } else { "Your PC woke up, so TunRay is checking the connection" }.into(),
                    );
                    trigger = Some(if cfg!(target_os = "android") { "after the phone woke up" } else { "after the PC woke up" });
                    next_health = now + Duration::from_secs(3);
                    next_net = now + Duration::from_secs(5);
                }
                last_tick = clock;

                if now >= next_net {
                    // Android says at once when the network changes, so looking is free there.
                    next_net = now + Duration::from_secs(if cfg!(target_os = "android") { 1 } else { 3 });
                    let NetworkLook { conflicts_changed, signature: sig, full_vpns } = me.look_at_network().await;
                    me.watch_newcomers(&mut newcomers, full_vpns.as_deref()).await;
                    if me.note_held_up(full_vpns.as_deref()).await {
                        trigger = Some("after the network changed");
                        next_health = now + Duration::from_secs(3);
                    }
                    if newcomers.waiting() {
                        next_net = now + Duration::from_secs(1);
                    }
                    if conflicts_changed {
                        me.broadcast_state().await;
                    }
                    if let Some(old) = &net_sig
                        && *old != sig
                    {
                        me.reread_home();
                        me.renew_patience();
                        me.net_moves.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        // The WARP scout learns which network this is soon after.
                        next_scout = next_scout.min(now + Duration::from_secs(5));
                        if me.inner.lock().await.phase == ConnPhase::On {
                            me.push_log("info", "app", "The network changed, so TunRay is checking the connection".into());
                            trigger = Some("after the network changed");
                            next_health = now + Duration::from_secs(if cfg!(target_os = "android") { 1 } else { 3 });
                        }
                    }
                    net_sig = Some(sig);
                }

                if now >= next_subs {
                    next_subs = now + Duration::from_secs(300);
                    let d = me.clone();
                    tokio::spawn(async move { d.auto_update_subs().await });
                }

                if now >= next_retest {
                    next_retest = now + Duration::from_secs(30);
                    let d = me.clone();
                    tokio::spawn(async move { d.maybe_retest().await });
                }

                if now >= next_scout {
                    next_scout = now + Duration::from_secs(60);
                    let d = me.clone();
                    tokio::spawn(async move { d.scout_tick().await });
                }

                // A VPN that is about to take over can stop the server from answering. That isn't the server's fault.
                if now >= next_health && !newcomers.waiting() && !me.recovering.load(std::sync::atomic::Ordering::SeqCst) {
                    match me.probe_once().await {
                        None => {
                            misses = 0;
                            trigger = None;
                            next_health = Instant::now() + HEALTH_EVERY;
                        }
                        Some(Some(_)) => {
                            misses = 0;
                            me.server_answers();
                            me.misses.store(0, std::sync::atomic::Ordering::SeqCst);
                            trigger = None;
                            next_health = Instant::now() + HEALTH_EVERY;
                            if me.inner.lock().await.vpn.is_some() {
                                let d = me.clone();
                                tokio::spawn(async move { d.remember_addresses().await });
                            }
                        }
                        Some(None) if trigger.is_none() && me.inner.lock().await.settings.auto_switch => {
                            // Checked again soon while nothing answers, then at the usual pace.
                            let streak = me.misses.load(std::sync::atomic::Ordering::SeqCst);
                            let d = me.clone();
                            tokio::spawn(async move { d.after_miss("during a routine check", false).await });
                            next_health = Instant::now() + if streak < 6 { Duration::from_secs(10) } else { HEALTH_EVERY };
                        }
                        Some(None) => {
                            misses += 1;
                            if misses >= 2 || trigger.is_some() {
                                let reason = trigger.take().unwrap_or("during a routine check");
                                misses = 0;
                                let d = me.clone();
                                tokio::spawn(async move { d.recover_connection(reason).await });
                                next_health = Instant::now() + HEALTH_EVERY;
                            } else {
                                // One miss can be a blip, so look again soon before acting.
                                next_health = Instant::now() + Duration::from_secs(5);
                            }
                        }
                    }
                }
            }
        });
    }

    pub async fn save_diagnostics(&self) -> Result<String> {
        use std::fmt::Write as _;
        let snap = self.snapshot().await;
        let (profiles, settings) = {
            let inner = self.inner.lock().await;
            (inner.profiles.clone(), inner.settings.clone())
        };
        let mut r = String::new();
        let _ = writeln!(r, "TunRay diagnostics");
        let _ = writeln!(r, "Server names, addresses, hostnames, IDs and IP addresses are removed.\n");
        let _ = writeln!(r, "Engine:        vpnd {}", env!("CARGO_PKG_VERSION"));
        let _ = writeln!(r, "Core:          Xray {} ({})", snap.core.version, if snap.core.verified { "hash verified" } else { "FAILED integrity check" });
        let _ = writeln!(r, "{:<15}{}", format!("{}:", vpn_core::OS), crate::diagnostics::system_version());
        let _ = writeln!(r, "Created:       {} ms since 1970 (UTC)", now_ms());
        let _ = writeln!(r, "\n[Connection]");
        let live = snap.conn.live_id.as_ref().and_then(|id| profiles.iter().position(|p| &p.id == id)).map(|i| format!("server {}", i + 1)).unwrap_or_else(|| "none".into());
        let _ = writeln!(r, "Phase:         {:?}, via {live}", snap.conn.phase);
        let mode = if snap.conn.vpn_mode {
            "VPN mode"
        } else if snap.conn.system_proxy {
            if cfg!(windows) { "Whole PC (Windows proxy)" } else { "Whole PC (system proxy)" }
        } else {
            "App ports"
        };
        let _ = writeln!(r, "Mode:          {mode}");
        let service = tokio::task::spawn_blocking(vpn_svc::scm::query).await.map(|s| s.to_string()).unwrap_or_else(|_| "unknown".into());
        let in_pf = std::env::current_exe().ok().is_some_and(|e| vpn_svc::secure::in_program_files(&e));
        let _ = writeln!(r, "VPN service:   {service}; installed in {}: {}", if cfg!(windows) { "Program Files" } else { "the system" }, if in_pf { "yes" } else { "no" });
        let _ = writeln!(r, "Routing:       {} with {} active rule(s)", snap.routing_mode, snap.rule_count);
        let _ = writeln!(r, "Auto recovery: {}", if settings.auto_switch { "on" } else { "off" });
        let probe_host = url::Url::parse(&settings.probe_url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let _ = writeln!(r, "Tests:         {} at once, {} s timeout, probe host {probe_host}", settings.test_concurrency, settings.test_timeout_secs);
        let speed_host = url::Url::parse(&tester::speed_url(&settings.speed_url, 1)).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let _ = writeln!(r, "Speed tests:   up to {} MB in {} s, from {speed_host}", settings.speed_mb, settings.speed_secs);
        let _ = writeln!(r, "\n[Servers] {}", snap.servers.len());
        for (i, s) in snap.servers.iter().enumerate() {
            let last = match &s.real {
                Some(LastResult::Ok { ms }) => format!("works, {ms} ms"),
                Some(LastResult::Reachable { ms }) => format!("reachable, {ms} ms"),
                Some(LastResult::Failed { reason }) => format!("failed: {}", crate::diagnostics::scrub_line(reason, &profiles)),
                Some(LastResult::Unsupported { reason }) => format!("unsupported: {reason}"),
                None => "not tested".into(),
            };
            let _ = writeln!(r, "server {:<3} {} · {} · {} · {last}", i + 1, s.protocol, s.transport, s.security);
        }
        let _ = writeln!(r, "\n[Health] last {} checks", snap.health.len());
        let ok: Vec<u32> = snap.health.iter().filter_map(|h| h.ms).collect();
        if !snap.health.is_empty() {
            let _ = writeln!(r, "answered {} of {}, average {} ms", ok.len(), snap.health.len(), if ok.is_empty() { 0 } else { ok.iter().sum::<u32>() / ok.len() as u32 });
        }
        let _ = writeln!(r, "\n[Other VPN and proxy apps]");
        if snap.conflicts.is_empty() {
            let _ = writeln!(r, "none found");
        }
        for c in &snap.conflicts {
            let _ = writeln!(r, "{}: {}{}", c.kind, c.name, if c.blocks_tun { " (blocks VPN mode)" } else { "" });
        }
        let _ = writeln!(r, "\n[Network adapters] (names only)");
        for a in vpn_core::netenv::adapters().unwrap_or_default().iter().filter(|a| a.up) {
            let _ = writeln!(r, "{} · type {}{}", a.name, a.if_type, if vpn_core::netenv::is_tunnel(a) { " · tunnel" } else { "" });
        }
        let _ = writeln!(r, "\n[Log] last 400 lines");
        for line in self.logfile.tail(400) {
            let _ = writeln!(r, "{}", crate::diagnostics::scrub_line(&line, &profiles));
        }
        let name = format!("tunray-diagnostics-{}.txt", now_ms() / 1000);
        let path = crate::diagnostics::downloads_dir().join(name);
        std::fs::write(&path, r).with_context(|| format!("saving {}", path.display()))?;
        self.push_log("info", "app", if cfg!(target_os = "android") { "Saved a diagnostics report" } else { "Saved a diagnostics report to the Downloads folder" }.into());
        Ok(path.display().to_string())
    }

    pub async fn save_backup(&self) -> Result<String> {
        self.save_backup_to(&crate::diagnostics::downloads_dir()).await
    }

    async fn save_backup_to(&self, dir: &std::path::Path) -> Result<String> {
        // A file that couldn't be read at start-up left defaults in memory, and a backup of those would look complete.
        for name in [PROFILES, SUBSCRIPTIONS, SETTINGS] {
            if self.store.is_held(name) {
                bail!("{name} couldn't be read when TunRay started, so a backup now would miss what's in it. Fix or remove the file and restart TunRay first");
            }
        }
        let bytes = {
            let inner = self.inner.lock().await;
            serde_json::to_vec_pretty(&crate::backup::build(&inner.profiles, &inner.subs, &inner.settings, now_ms()))?
        };
        let stamp = crate::backup::stamp(now_ms());
        let mut path = dir.join(format!("tunray-backup-{stamp}.json"));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("tunray-backup-{stamp}-{n}.json"));
            n += 1;
        }
        std::fs::write(&path, bytes).with_context(|| format!("saving {}", path.display()))?;
        self.push_log("info", "app", if cfg!(target_os = "android") { "Saved a backup" } else { "Saved a backup to the Downloads folder" }.into());
        Ok(path.display().to_string())
    }

    /// Nothing is changed until the whole file has been read and checked. Replace disconnects first, since the server
    /// in use may not be in the backup.
    pub async fn restore_backup(self: &Arc<Self>, base64: String, mode: RestoreMode, take_settings: bool) -> Result<RestoreReport> {
        use base64::Engine;
        if base64.len() > crate::backup::MAX_BYTES / 3 * 4 + 8 {
            bail!("This file is too large to be a TunRay backup");
        }
        let bytes = base64::engine::general_purpose::STANDARD.decode(base64.trim()).map_err(|_| anyhow::anyhow!("This file isn't a TunRay backup"))?;
        let parsed = crate::backup::read(&bytes).map_err(anyhow::Error::msg)?;
        let replace = mode == RestoreMode::Replace;
        let mut kept = None;
        if replace {
            let busy = {
                let inner = self.inner.lock().await;
                if inner.testing.is_some() {
                    bail!("Wait for the test to finish before you restore a backup");
                }
                if !inner.updating.is_empty() {
                    bail!("Wait for the subscription update to finish before you restore a backup");
                }
                // A file that would be refused below is refused before the disconnect too.
                let cur = crate::backup::State { profiles: inner.profiles.clone(), subs: inner.subs.clone(), settings: inner.settings.clone() };
                crate::backup::restore(&cur, parsed.clone(), mode, take_settings, String::new).map_err(anyhow::Error::msg)?;
                inner.phase != ConnPhase::Off || inner.queued.is_some()
            };
            // The list a Replace drops is saved first, so restoring that file undoes it.
            // Tests keep the copy out of the real Downloads folder.
            let into = if cfg!(test) { std::env::temp_dir().join("tunray-test-backups") } else { crate::diagnostics::downloads_dir() };
            let _ = std::fs::create_dir_all(&into);
            kept = Some(self.save_backup_to(&into).await.map_err(|e| anyhow::anyhow!("Your current list couldn't be saved first, so nothing was replaced: {e:#}"))?);
            if busy || self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
                self.disconnect().await?;
            }
        }
        let (mut report, settings, failed) = {
            let mut inner = self.inner.lock().await;
            if replace && (inner.phase != ConnPhase::Off || inner.queued.is_some() || inner.testing.is_some() || !inner.updating.is_empty()) {
                bail!("Something started while the backup was read. Try the restore again");
            }
            let cur = crate::backup::State { profiles: inner.profiles.clone(), subs: inner.subs.clone(), settings: inner.settings.clone() };
            let mut n = 0u32;
            let base = now_ms();
            let (next, mut report) = crate::backup::restore(&cur, parsed, mode, take_settings, || {
                n += 1;
                format!("{base:x}{n}")
            })
            .map_err(anyhow::Error::msg)?;
            report.kept = kept;
            inner.profiles = next.profiles;
            inner.subs = next.subs;
            inner.prune_entries(&Default::default());
            if replace {
                inner.groups.clear();
                self.persist_in(&inner, &[GROUPS]);
            }
            let ids: std::collections::HashSet<String> = inner.profiles.iter().map(|p| p.id.clone()).collect();
            inner.results.retain(|k, _| ids.contains(k));
            if inner.settings.last_server.as_ref().is_some_and(|id| !ids.contains(id)) {
                inner.settings.last_server = None;
            }
            // Settings go in through set_settings below, which also refreshes a live connection when they need it.
            // Server list last, so a failure part-way leaves subscriptions that a later update fills in.
            let failed = self.persist_in(&inner, &[SUBSCRIPTIONS, RESULTS, PROFILES]);
            for name in &failed {
                report.notes.push(format!("{name} couldn't be saved, so what was restored into it lasts only until TunRay closes."));
            }
            (report, next.settings, failed)
        };
        if failed.is_empty() {
            self.push_log("info", "app", format!("Restored a backup: {} servers, {} subscriptions and {} rules added", report.servers_added, report.subs_added, report.rules_added));
        }
        let mut body = serde_json::to_value(&settings)?;
        if let Some(o) = body.as_object_mut() {
            o.remove("presets");
        }
        if let Err(e) = self.set_settings(body).await {
            report.notes.push(format!("The restored settings couldn't be applied: {e:#}"));
        }
        self.broadcast_state().await;
        Ok(report)
    }

    pub fn activity(&self) -> Vec<ActivityEntry> {
        let mut v: Vec<ActivityEntry> = self.activity.lock().map(|g| g.0.values().cloned().collect()).unwrap_or_default();
        v.sort_by_key(|e| std::cmp::Reverse(e.last));
        v
    }

    pub fn clear_activity(&self) {
        if let Ok(mut g) = self.activity.lock() {
            g.0.clear();
            g.1.clear();
        }
        if let Ok(mut n) = self.names.lock() {
            n.clear();
        }
    }

    pub fn logs(&self) -> Vec<LogLine> {
        self.logs.lock().map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }

    pub fn clear_logs(&self) {
        if let Ok(mut l) = self.logs.lock() {
            l.clear();
        }
    }

    pub async fn settings(&self) -> serde_json::Value {
        let inner = self.inner.lock().await;
        let mut s = inner.settings.clone();
        s.system_proxy = inner.want_system_proxy;
        let mut v = serde_json::to_value(&s).unwrap_or_default();
        v["presets"] = serde_json::to_value(vpn_core::routing::PRESETS).unwrap_or_default();
        v
    }

    /// Rule changes reach a live session through its core's routing API, so the connection stays up. Port and core
    /// option changes reconnect it.
    pub async fn set_settings(self: &Arc<Self>, value: serde_json::Value) -> Result<serde_json::Value> {
        let mut next: Settings = serde_json::from_value(value).context("those settings are not in a shape the engine understands")?;
        check_settings(&mut next)?;
        let warp_moved;
        let (routing_changed, conn_changed, live, kill_changed, vpn_live, redial, shape_changed) = {
            let mut inner = self.inner.lock().await;
            warp_moved = inner.settings.warp_country != next.warp_country;
            if warp_moved {
                self.forget_warp_countries(&inner);
            }
            let routing_changed = inner.settings.routing != next.routing;
            let o = &inner.settings;
            // A changed split or fingerprint changes how the live server is dialled, so the connection starts again.
            let shape_changed = shaping(o) != shaping(&next);
            let kill_changed = (o.kill_switch, o.kill_switch_lan) != (next.kill_switch, next.kill_switch_lan) || shape_changed;
            let vpn_live = inner.vpn.as_ref().filter(|_| inner.phase == ConnPhase::On).map(|v| v.0.id.clone());
            // The log level reaches the core at its next start, so it doesn't count.
            let redial = o.mux != next.mux || shape_changed;
            let conn_changed = (o.socks_port, o.http_port, o.local_auth, o.allow_lan, o.fixed_ports) != (next.socks_port, next.http_port, next.local_auth, next.allow_lan, next.fixed_ports) || redial;
            let ports_moved = o.fixed_ports != next.fixed_ports;
            next.settings_rev = o.settings_rev;
            let bypass_changed = o.bypass != next.bypass;
            // The engine owns this. A settings object fetched earlier must not roll it back.
            next.last_server = o.last_server.clone();
            if bypass_changed {
                self.bypass_dirty.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            // The system proxy has its own switch, so an older settings object must not undo it.
            next.system_proxy = inner.want_system_proxy;
            // Same for VPN mode, which set_vpn_mode owns.
            next.vpn_mode = o.vpn_mode;
            inner.settings = next.clone();
            if ports_moved {
                inner.port_fallback = None;
            }
            // Ways in found with the old split settings say nothing about the new ones.
            if shape_changed {
                inner.results.values_mut().for_each(|r| r.split = r.split.filter(|s| *s == vpn_core::antifilter::Step::Entry));
                let mut nr = self.net_results.lock().unwrap_or_else(|e| e.into_inner());
                nr.forget_splits();
                self.save_net_results(&nr);
            }
            self.persist(&inner);
            // Only a proxy session uses the local ports and core options. VPN mode doesn't pass them to the service,
            // so its server stays up. Rules reach both through apply_routing.
            let live = inner.session.as_ref().map(|s| s.profile.id.clone());
            (routing_changed, conn_changed, live, kill_changed, vpn_live, redial, shape_changed)
        };
        // WARP comes out elsewhere only over a new connection.
        let warp_live = if warp_moved { self.live_warp().await } else { None };
        // A new split or fingerprint dials the server again inside the running session. The kill switch changes in place.
        let warp_again = warp_live.is_some();
        if let Some(id) = warp_live {
            self.connect(id, true).await?;
        } else if kill_changed && let Some(id) = vpn_live {
            if shape_changed || !self.set_kill_live().await {
                self.connect(id, true).await?;
            }
        } else if kill_changed && !next.kill_switch && self.blocked.load(std::sync::atomic::Ordering::SeqCst) && self.inner.lock().await.phase == ConnPhase::Off {
            // A connect still running sent the old setting. It applies the new one when it finishes.
            self.svc_stop().await?;
        }
        if conn_changed && live.is_some() && !warp_again {
            self.refresh_core(redial).await;
        } else if routing_changed {
            // A connect that's still running picks the rules up when it finishes.
            self.apply_routing().await;
        }
        if !conn_changed && self.bypass_dirty.swap(false, std::sync::atomic::Ordering::SeqCst) {
            self.apply_system_proxy().await;
        }
        if routing_changed && let Ok(mut g) = self.activity.lock() {
            let routing = next.routing.clone();
            let (map, dirty) = &mut *g;
            for e in map.values_mut() {
                e.rule = routing.matching(&e.host).map(|r| r.matcher.clone());
                dirty.insert(e.host.clone());
            }
        }
        self.broadcast_state().await;
        Ok(self.settings().await)
    }

    /// Puts changed local ports and connection options into the live App ports or Whole PC connection without
    /// stopping it. `redial` dials the server again with them, after a throwaway core shows it still answers that way.
    async fn refresh_core(self: &Arc<Self>, redial: bool) {
        let (id, core, profile, held, sys, probe) = {
            let inner = self.inner.lock().await;
            let Some(s) = inner.session.as_ref().filter(|_| inner.phase == ConnPhase::On) else { return };
            // Built again, so split settings that changed (and the kept splits they cleared) reach the redial.
            let profile = if redial { inner.profiles.iter().find(|p| p.id == s.profile.id).map(|p| inner.ready(p)).unwrap_or_else(|| s.profile.clone()) } else { s.profile.clone() };
            (s.profile.id.clone(), s.handle(), profile, s.local.system_port, inner.want_system_proxy, inner.settings.probe_url.clone())
        };
        let (local, mut tuning) = self.local_for(sys, true, held).await;
        if self.inner.lock().await.results.get(&id).is_some_and(|r| r.direct_around_vpn) {
            tuning.interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        }
        let t0 = std::time::Instant::now();
        let r: Result<()> = async {
            if !redial {
                return core.set_local(&vpn_core::xray::config::local_inbounds(&local)).await;
            }
            let (_, bin) = self.cores.active_binary()?;
            if !vpn_core::xray::config::swappable(&profile) {
                bail!("this server needs a fresh start");
            }
            if let Err(e) = connect::prove(&bin, &profile, &probe, &tuning).await {
                self.failure(
                    "switch_failed",
                    profile.name.clone(),
                    Some(profile.name.clone()),
                    format!("{} didn't answer with the new settings", profile.name),
                    format!("The connection keeps the settings it had until you reconnect. {}", plain_error(&format!("{e:#}"))),
                    false,
                );
                return Ok(());
            }
            connect::swap(&core, &profile, &profile, &local, &tuning).await
        }
        .await;
        match r {
            Ok(()) => {
                let mut inner = self.inner.lock().await;
                if let Some(s) = inner.session.as_mut().filter(|s| s.handle().same(&core)) {
                    s.local = local;
                    if redial {
                        s.profile = profile;
                    }
                }
                drop(inner);
                self.push_log("info", "app", format!("Settings applied to the live connection in {} ms", t0.elapsed().as_millis()));
                self.apply_system_proxy().await;
            }
            Err(e) => {
                self.push_log("warning", "app", format!("The settings couldn't be changed in place, so the connection starts again: {e:#}"));
                let _ = self.connect(id, true).await;
            }
        }
    }

    /// Turns the kill switch on, changes it or turns it off for the running VPN-mode session. False when the service
    /// is too old to, and the session has to start again instead.
    async fn set_kill_live(self: &Arc<Self>) -> bool {
        let Some(v) = self.service_version().await.filter(|v| *v >= vpn_svc::proto::SWAP_VERSION) else { return false };
        let settings = self.inner.lock().await.settings.clone();
        let kill = match kill_options(&settings, v) {
            Ok(k) => k,
            Err(_) => return false,
        };
        match self.svc_call(vpn_svc::proto::Request::SetKillSwitch { kill_switch: kill }).await {
            Ok(st) => {
                self.set_blocked(st.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false));
                self.live_under_block.store(kill.is_some(), std::sync::atomic::Ordering::SeqCst);
                self.push_log("info", "app", format!("The kill switch is {} for the live connection", if kill.is_some() { "on" } else { "off" }));
            }
            Err(e) => {
                // Turning it on was refused, say next to another VPN, so the setting goes back.
                {
                    let mut inner = self.inner.lock().await;
                    if kill.is_some() {
                        inner.settings.kill_switch = false;
                        self.persist(&inner);
                    }
                }
                self.notice("error", "The kill switch couldn't be turned on", Some(plain_error(&format!("{e:#}"))));
            }
        }
        true
    }

    /// The service's protocol version, asked once per link.
    async fn service_version(self: &Arc<Self>) -> Option<u32> {
        let link = self.svc_link().await.ok()?;
        let known = self.svc_version.lock().ok().and_then(|g| g.as_ref().filter(|(w, _)| w.upgrade().is_some_and(|l| Arc::ptr_eq(&l, &link))).map(|(_, v)| *v));
        if known.is_some() {
            return known;
        }
        let hello = tokio::time::timeout(std::time::Duration::from_secs(3), link.call(vpn_svc::proto::Request::Hello)).await.ok()?.ok()?;
        let v = serde_json::from_value::<vpn_svc::proto::Hello>(hello).ok()?.version;
        if let Ok(mut g) = self.svc_version.lock() {
            *g = Some((Arc::downgrade(&link), v));
        }
        Some(v)
    }

    /// The time of a server that just won a race, if it did in the last 20 s.
    fn proven(&self, id: &str) -> Option<u32> {
        let g = self.proven.lock().ok()?;
        g.as_ref().filter(|(p, _, at)| p == id && at.elapsed() < std::time::Duration::from_secs(20)).map(|(_, ms, _)| *ms)
    }

    /// The server dialled by an address looked up earlier, when there is one.
    fn pinned(&self, p: &Profile) -> Profile {
        match self.addrs.lock().ok().and_then(|a| a.get(&p.address).copied()) {
            Some(ip) => vpn_core::xray::config::pin_address(p, ip),
            None => p.clone(),
        }
    }

    /// Puts the current rules into the live connection without dropping it. Only if the core can't take them (a
    /// service from an older version, say) does the connection restart with them.
    async fn apply_routing(self: &Arc<Self>) {
        // Rules are read after the lock, so whichever call runs last applies the saved set.
        let _turn = self.routing_lock.lock().await;
        let (routing, proxy, vpn) = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::On {
                return;
            }
            (inner.settings.routing.clone(), inner.session.as_ref().map(|s| (s.profile.id.clone(), s.handle(), s.local.clone(), s.tun)), inner.vpn.as_ref().map(|(p, _)| p.id.clone()))
        };
        let t = std::time::Instant::now();
        let mut moved = None;
        let (id, r) = if let Some((id, handle, local, tun)) = proxy {
            let old = handle.rules();
            let new = vpn_core::xray::config::live_rules_for(&routing, tun);
            let r = handle.set_rules(new.clone()).await;
            if r.is_ok() {
                moved = Some((old, new, local));
            }
            (id, r)
        } else if let Some(id) = vpn {
            // The service resets the connections the change moves itself.
            (id, self.svc_call(vpn_svc::proto::Request::SetRouting { routing }).await.map(drop))
        } else {
            return;
        };
        if let Some((old, new, local)) = moved {
            let me = self.clone();
            tokio::spawn(async move { me.reset_local(old, new, local).await });
        }
        match r {
            Ok(()) => self.push_log("info", "app", format!("Rules applied to the live connection in {} ms", t.elapsed().as_millis())),
            Err(e) => {
                self.push_log("warning", "app", format!("The rules couldn't be changed in place, so the connection restarts with them: {e:#}"));
                let _ = self.connect(id, true).await;
            }
        }
    }

    /// Proxy mode: Xray keeps an open connection on the route it started with, so the ones a rule change moves are
    /// reset through the service, which can do it as SYSTEM, and the apps reconnect under the new rules.
    async fn reset_local(self: &Arc<Self>, old: Vec<serde_json::Value>, new: Vec<serde_json::Value>, local: LocalInbound) {
        if old == new {
            return;
        }
        let ports: Vec<u16> = [Some(local.socks_port), Some(local.http_port), local.system_port].into_iter().flatten().collect();
        let keep: Vec<u16> = match self.flows.lock() {
            Ok(flows) => flows.iter().filter(|(_, f)| !vpn_core::xray::reroute::route_changed(&old, &new, &flow_of(&f.host, f.port, &f.inbound))).map(|(p, _)| *p).collect(),
            Err(_) => Vec::new(),
        };
        if self.inner.lock().await.vpn_service == "missing" {
            let why = if cfg!(target_os = "android") { "" } else { " Resetting them needs the installed version of TunRay." };
            self.push_log("info", "app", format!("Open connections keep their old route until they reconnect.{why}"));
            return;
        }
        let r = match self.svc_link_running().await {
            Ok(link) => link.call(vpn_svc::proto::Request::ResetConnections { ports, keep }).await,
            Err(e) => Err(e),
        };
        match r {
            Ok(v) => {
                let n = v.get("reset").and_then(serde_json::Value::as_u64).unwrap_or(0);
                if n > 0 {
                    self.push_log("info", "app", format!("Reset {n} open connection(s) so they follow the new rules"));
                }
            }
            Err(e) => self.push_log("warning", "app", format!("Open connections keep their old route until they reconnect, since they couldn't be reset: {e:#}")),
        }
    }

    /// The service link, reconnected if it dropped, but without starting a service that isn't running.
    async fn svc_link_running(self: &Arc<Self>) -> Result<Arc<crate::vpnsvc::SvcLink>> {
        if let Some(l) = self.svc.lock().await.clone().filter(|l| l.alive()) {
            return Ok(l);
        }
        let l = self.svc_connect().await?;
        *self.svc.lock().await = Some(l.clone());
        Ok(l)
    }

    async fn svc_link(self: &Arc<Self>) -> Result<Arc<crate::vpnsvc::SvcLink>> {
        let mut guard = self.svc.lock().await;
        if let Some(l) = guard.as_ref().filter(|l| l.alive()) {
            return Ok(l.clone());
        }
        let link = match self.svc_connect().await {
            Ok(l) => l,
            Err(first) => {
                // The pipe isn't there. Ask Windows why, and start a stopped service and try once more.
                let state = tokio::task::spawn_blocking(vpn_svc::scm::query).await.unwrap_or(vpn_svc::scm::SvcState::Unknown("query failed".into()));
                let started = !cfg!(test)
                    && matches!(state, vpn_svc::scm::SvcState::Stopped { .. } | vpn_svc::scm::SvcState::Starting)
                    && (state == vpn_svc::scm::SvcState::Starting || tokio::task::spawn_blocking(vpn_svc::scm::start).await.is_ok_and(|r| r.is_ok()));
                let mut link = None;
                if started {
                    for _ in 0..40 {
                        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
                        if let Ok(l) = self.svc_connect().await {
                            link = Some(l);
                            break;
                        }
                    }
                }
                match link {
                    Some(l) => l,
                    None => bail!("{}", explain_service(&state, &first)),
                }
            }
        };
        *guard = Some(link.clone());
        Ok(link)
    }

    async fn svc_connect(self: &Arc<Self>) -> Result<Arc<crate::vpnsvc::SvcLink>> {
        // One at a time and in order: a "blocking" handled after the "not blocking" that followed it would stick.
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let weak = Arc::downgrade(self);
        tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                let Some(d) = weak.upgrade() else { return };
                match ev {
                    crate::vpnsvc::LinkEvent::Svc(ev) => d.on_svc_event(ev).await,
                    crate::vpnsvc::LinkEvent::Dropped => drop(tokio::spawn(d.on_link_dropped())),
                }
            }
        });
        let link = crate::vpnsvc::SvcLink::connect(move |ev| {
            let _ = tx.send(ev);
        })
        .await;
        #[cfg(target_os = "macos")]
        borrow_relay(link.as_ref().ok()).await;
        Ok(Arc::new(link?))
    }

    fn spawn_connect(&self, work: impl std::future::Future<Output = ()> + Send + 'static) {
        let cancel = self.connecting.lock().unwrap_or_else(|e| e.into_inner()).clone();
        tokio::spawn(async move {
            tokio::select! {
                () = work => {}
                () = cancel.cancelled() => {}
            }
        });
    }

    async fn svc_call(self: &Arc<Self>, req: vpn_svc::proto::Request) -> Result<serde_json::Value> {
        let link = self.svc_link().await?;
        link.call(req).await
    }

    /// The direct test as the app shows it: only while VPN mode and its kill switch run, and not past its end.
    fn direct_view(&self, inner: &Inner) -> Option<DirectTestView> {
        let on = inner.vpn.is_some() && inner.settings.kill_switch;
        self.direct.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|d| on && now_ms() < d.until)
    }

    /// Every address of a server, looked up by the service, since Windows' own lookups are blocked.
    async fn addresses_of(self: &Arc<Self>, p: &Profile) -> Result<Vec<std::net::IpAddr>> {
        if let Ok(ip) = p.address.parse() {
            return Ok(vec![ip]);
        }
        let v = self.svc_call(vpn_svc::proto::Request::Lookup { names: vec![p.address.clone()] }).await?;
        let ips: Vec<_> = v["found"].as_object().into_iter().flat_map(|m| m.values()).filter_map(|x| x.as_array()).flatten().filter_map(|ip| ip.as_str()?.parse().ok()).collect();
        if ips.is_empty() {
            bail!("The server's address couldn't be looked up");
        }
        Ok(ips)
    }

    /// Lets apps reach one saved server outside VPN mode for a few minutes, or ends that. The kill switch keeps
    /// blocking everything else. The server in use is refused: odd test traffic could get its address blocked.
    pub async fn direct_test(self: &Arc<Self>, id: Option<String>, minutes: Option<u32>) -> Result<Vec<String>> {
        let Some(id) = id else {
            let on = self.direct.lock().unwrap_or_else(|e| e.into_inner()).is_some();
            if on {
                // The app keeps showing it as on when the service couldn't be told.
                self.svc_call(vpn_svc::proto::Request::DirectTest { addresses: Vec::new(), secs: 0 }).await?;
                *self.direct.lock().unwrap_or_else(|e| e.into_inner()) = None;
                self.push_log("info", "app", "The direct test is off".into());
            }
            self.broadcast_state().await;
            return Ok(Vec::new());
        };
        let (profile, live) = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::On || inner.vpn.is_none() || !inner.settings.kill_switch {
                bail!("A direct test needs VPN mode connected with its kill switch on. Without them nothing blocks it.");
            }
            let find = |id: &str| inner.profiles.iter().find(|p| p.id == id).cloned();
            let live = inner.vpn.as_ref().map(|v| v.0.clone()).context("VPN mode isn't on")?;
            let entry = vpn_core::chain::dialled(&live);
            let p = find(&id).context("That server is no longer in your list")?;
            if vpn_core::chain::entry_of(&inner.with_entry(&p)).is_some() {
                bail!("This server always goes through an entry server, so it can't be tested directly");
            }
            (p, [live, entry])
        };
        const LIVE: &str = "TunRay is connected through that server, so testing it could cut you off. Pick another one.";
        if live.iter().any(|l| l.id == profile.id || l.address.eq_ignore_ascii_case(&profile.address)) {
            bail!(LIVE);
        }
        if self.service_version().await.is_none_or(|v| v < vpn_svc::proto::DIRECT_TEST_VERSION) {
            bail!("A direct test needs a newer TunRay service. Reinstall TunRay to update it.");
        }
        let mut ips = self.addresses_of(&profile).await?;
        for l in &live {
            // One that can't be compared is refused too.
            if self.addresses_of(l).await?.iter().any(|ip| ips.contains(ip)) {
                bail!(LIVE);
            }
        }
        ips.truncate(vpn_svc::proto::MAX_DIRECT_ADDRESSES);
        let addresses: Vec<String> = ips.iter().map(|ip| ip.to_string()).collect();
        let secs = minutes.unwrap_or(10).clamp(1, vpn_svc::proto::MAX_DIRECT_SECS / 60) * 60;
        self.svc_call(vpn_svc::proto::Request::DirectTest { addresses: addresses.clone(), secs }).await?;
        let until = now_ms() + u64::from(secs) * 1000;
        *self.direct.lock().unwrap_or_else(|e| e.into_inner()) = Some(DirectTestView { id, until });
        self.push_log("warning", "app", format!("Apps can reach {} outside VPN mode for {} minutes", profile.name, secs / 60));
        self.broadcast_state().await;
        // So the switch in the app goes off with it.
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(secs.into())).await;
            let over = {
                let mut d = me.direct.lock().unwrap_or_else(|e| e.into_inner());
                let mine = d.as_ref().is_some_and(|d| d.until == until);
                if mine {
                    *d = None;
                }
                mine
            };
            if over {
                me.broadcast_state().await;
            }
        });
        Ok(addresses)
    }

    /// Sent straight away, with no Status first: a Start this engine sent a moment ago may not show as starting yet,
    /// and the service orders a Stop after every Start it read before it. Stopping an idle service does nothing.
    async fn svc_stop(self: &Arc<Self>) -> Result<()> {
        let mut link = self.svc.lock().await.clone().filter(|l| l.alive());
        // A dropped link doesn't mean VPN mode is off: the service keeps a session it was asked to start. A service
        // that isn't running has none, so it isn't started just to be stopped.
        if link.is_none() && (self.inner.lock().await.settings.vpn_mode || self.blocked.load(std::sync::atomic::Ordering::SeqCst)) {
            link = Some(self.svc_link_running().await?);
        }
        if let Some(link) = link {
            let st = link.call(vpn_svc::proto::Request::Stop).await?;
            // Stop also ends the kill switch's block.
            if self.set_blocked(st.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false)) {
                self.broadcast_state().await;
            }
        }
        Ok(())
    }

    /// VPN mode can't run without the service, so a start that picked it goes back to the mode used last.
    async fn service_found(self: &Arc<Self>, ok: bool) {
        let mut inner = self.inner.lock().await;
        inner.vpn_service = if ok { "ready" } else { "missing" };
        if self.moved_to_vpn.swap(false, std::sync::atomic::Ordering::SeqCst) && !ok {
            inner.settings.vpn_mode = false;
            // A save meanwhile may have kept VPN mode as the last one.
            self.persist_later(&inner, &[SETTINGS]);
        }
    }

    /// Returns the server of a VPN-mode session the service still runs from before this engine started.
    async fn check_service(self: &Arc<Self>) -> Option<String> {
        let ok = self.svc_call(vpn_svc::proto::Request::Hello).await.is_ok();
        self.service_found(ok).await;
        let mut left = None;
        // The kill switch can still block from before this engine started, say after a crash.
        if ok && let Ok(v) = self.svc_call(vpn_svc::proto::Request::Status).await {
            self.set_blocked(v.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false));
            if let Ok(status) = serde_json::from_value::<vpn_svc::proto::Status>(v)
                && matches!(status.phase, vpn_svc::proto::Phase::Starting | vpn_svc::proto::Phase::Running)
            {
                left = Some(status.profile.unwrap_or_default());
            }
        }
        self.broadcast_state().await;
        left
    }

    /// The pipe to the service closed. The service keeps a session it was asked to start, so a VPN-mode session that's
    /// on stays on while the engine asks the service again, often at first and then every 2 s. It goes off once the service says it has no
    /// session, or Windows says the service stopped, or after LINK_GRACE without an answer.
    /// Boxed, since it reconnects through `svc_connect`, which spawns it.
    fn on_link_dropped(self: Arc<Self>) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(async move {
            // A step from the lost service's start no longer means anything.
            if self.start_stage.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
                self.broadcast_state().await;
            }
            self.recheck_block().await;
            self.watch_dropped_link().await;
            // The decoy relay went with the service. A new link brings the new one.
            #[cfg(target_os = "macos")]
            if vpn_core::decoy::relay().is_some() {
                tokio::time::sleep(LINK_RETRY).await;
                let _ = self.svc_link_running().await;
            }
        })
    }

    /// The link dropped while the kill switch blocked with no session. The block ends with the service process, and
    /// on its own once no client has had the pipe open for a while, so the engine opens the pipe again and asks.
    async fn recheck_block(self: &Arc<Self>) {
        if !self.blocked.load(std::sync::atomic::Ordering::SeqCst) || self.inner.lock().await.phase == ConnPhase::On {
            return;
        }
        tokio::time::sleep(LINK_RETRY).await;
        let blocking = match self.svc_link_running().await {
            Ok(link) => match tokio::time::timeout(LINK_ASK, link.call(vpn_svc::proto::Request::Status)).await {
                Ok(Ok(v)) => v.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false),
                _ => false,
            },
            Err(_) => false,
        };
        if self.set_blocked(blocking) {
            self.broadcast_state().await;
        }
    }

    /// One look at the service after its link dropped. A service that takes the pipe but never answers must not hold
    /// VPN mode on past LINK_GRACE.
    async fn look_at_service(self: &Arc<Self>, limit: std::time::Duration) -> LinkCheck {
        let look = async {
            let Ok(link) = self.svc_link_running().await else { return LinkCheck::NoService { stopped: service_stopped().await } };
            let status = link.call(vpn_svc::proto::Request::Status).await.ok().and_then(|v| serde_json::from_value(v).ok());
            status.map_or(LinkCheck::NoService { stopped: false }, LinkCheck::Status)
        };
        tokio::time::timeout(limit, look).await.unwrap_or(LinkCheck::NoService { stopped: false })
    }

    async fn watch_dropped_link(self: &Arc<Self>) {
        let watched = {
            let mut inner = self.inner.lock().await;
            match (&inner.phase, inner.vpn.as_ref().map(|(p, _)| p.id.clone())) {
                (ConnPhase::On, Some(id)) => {
                    inner.vpn_service = "lost";
                    Some((id, self.conn_gen.load(std::sync::atomic::Ordering::SeqCst)))
                }
                _ => None,
            }
        };
        let Some((id, generation)) = watched else { return };
        if self.link_watch.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        self.push_log("warning", "app", "The link to the VPN-mode service dropped. Checking whether VPN mode still runs".into());
        self.broadcast_state().await;
        let t0 = std::time::Instant::now();
        let outcome = loop {
            let (wait, limit) = link_look(t0.elapsed());
            tokio::time::sleep(wait).await;
            let unchanged = {
                let inner = self.inner.lock().await;
                inner.phase == ConnPhase::On && inner.vpn.as_ref().is_some_and(|(p, _)| p.id == id) && self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation
            };
            // A disconnect or a new connect took over, and talks to the service itself.
            if !unchanged {
                break None;
            }
            match link_lost_transition(t0.elapsed(), &self.look_at_service(limit).await) {
                LinkLost::Waiting => {}
                done => break Some(done),
            }
        };
        self.link_watch.store(false, std::sync::atomic::Ordering::SeqCst);
        {
            let mut inner = self.inner.lock().await;
            if inner.vpn_service == "lost" {
                inner.vpn_service = "ready";
            }
        }
        match outcome {
            Some(LinkLost::Gone(status)) => {
                self.push_log("warning", "app", format!("VPN mode is no longer running in the service ({})", status.error.as_deref().unwrap_or_default()));
                self.on_svc_event(vpn_svc::proto::Event::Status { status }).await;
            }
            Some(_) => {
                self.push_log("info", "app", "The VPN-mode service link is back, and VPN mode is still on".into());
                self.broadcast_state().await;
            }
            None => self.broadcast_state().await,
        }
    }

    /// Events can arrive after the reply to the Stop that ended the block, and a lagging link can lose one, so a
    /// block is asked about again a moment later. Otherwise the window could say traffic is blocked while it isn't.
    fn confirm_block(self: &Arc<Self>) {
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(BLOCK_CONFIRM).await;
            if !me.blocked.load(std::sync::atomic::Ordering::SeqCst) {
                return;
            }
            let Ok(Ok(v)) = tokio::time::timeout(LINK_ASK, me.svc_call(vpn_svc::proto::Request::Status)).await else { return };
            if me.set_blocked(v.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false)) {
                me.broadcast_state().await;
            }
        });
    }

    /// Takes the kill switch's state from the service. True when it changed.
    fn set_blocked(&self, blocked: bool) -> bool {
        let was = self.blocked.swap(blocked, std::sync::atomic::Ordering::SeqCst);
        if was != blocked {
            let line = if blocked { "The kill switch blocks traffic until VPN mode runs again" } else { "The kill switch no longer blocks traffic" };
            self.push_log(if blocked { "warning" } else { "info" }, "app", line.into());
        }
        was != blocked
    }

    /// VPN mode is off, but it's being started again in the background, and nothing blocks traffic meanwhile.
    fn retrying(&self) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        self.vpn_retry().is_some() && self.keep_vpn.load(SeqCst) && !self.blocked.load(SeqCst)
    }

    fn vpn_retry(&self) -> Option<Arc<VpnRetry>> {
        self.vpn_retry.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn end_vpn_retry(&self) {
        if let Some(l) = self.vpn_retry.lock().unwrap_or_else(|e| e.into_inner()).take() {
            l.end.cancel();
        }
    }

    /// VPN mode dropped or didn't start again. While the kill switch blocks traffic, or if VPN mode worked before, it's
    /// started again in the background.
    fn retry_vpn(self: &Arc<Self>, blocked: bool, id: String) {
        self.retry_vpn_with(blocked, false, id);
    }

    /// `hold`: the kill switch's block is gone, so it's asked for again before the first wait.
    fn retry_vpn_with(self: &Arc<Self>, blocked: bool, hold: bool, id: String) {
        if !(blocked || self.keep_vpn.load(std::sync::atomic::Ordering::SeqCst)) {
            let me = self.clone();
            tokio::spawn(async move {
                let inner = me.inner.lock().await;
                if inner.phase == ConnPhase::Off && inner.queued.is_none() {
                    me.note_over();
                }
            });
            return;
        }
        let this = {
            let mut running = self.vpn_retry.lock().unwrap_or_else(|e| e.into_inner());
            if running.is_some() {
                return;
            }
            running.insert(Default::default()).clone()
        };
        let me = self.clone();
        tokio::spawn(async move {
            if hold {
                me.hold_block(&this).await;
            }
            let out = CancellationToken::new();
            let gave_up = tokio::select! {
                g = me.retry_until_on(id, &this, &out) => g,
                () = me.count_tries(&out) => None,
            };
            me.vpn_retry.lock().unwrap_or_else(|e| e.into_inner()).take_if(|l| Arc::ptr_eq(l, &this));
            match gave_up {
                Some(after) => me.give_up(after).await,
                None => me.broadcast_state().await,
            }
        });
    }

    /// VPN mode is off, but it ran since the user last connected, and nothing else is connecting. A Disconnect or
    /// leaving VPN mode ends that, and while the kill switch blocks traffic, so does turning it off.
    fn owes_vpn(&self, inner: &Inner) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        let keep = self.keep_vpn.load(SeqCst);
        inner.phase == ConnPhase::Off
            && inner.queued.is_none()
            && inner.settings.vpn_mode
            && if self.blocked.load(SeqCst) { inner.settings.kill_switch && (keep || self.live_under_block.load(SeqCst)) } else { keep && inner.vpn_service != "missing" }
    }

    /// The connect generation a background retry may follow, or None when it has to end.
    async fn may_retry(&self, this: &VpnRetry) -> Option<u64> {
        let inner = self.inner.lock().await;
        (!this.end.is_cancelled() && self.owes_vpn(&inner)).then(|| self.conn_gen.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// Those of `order` that answer without VPN mode. Starting VPN mode takes apps offline until the server answers, so
    /// one that can't isn't started. OpenVPN servers only need the internet to be there.
    async fn answering(&self, order: Vec<String>, names: &HashMap<String, Profile>) -> Vec<String> {
        let (tests, opts, probe) = {
            let inner = self.inner.lock().await;
            let tests: Vec<Profile> =
                order.iter().filter_map(|id| names.get(id)).filter(|p| !matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. })).map(|p| inner.ready(&self.pinned(p))).collect();
            let tests: Vec<Profile> = tests.iter().filter_map(|p| inner.other_way(p)).chain(tests.iter().cloned()).collect();
            let opts = TestOptions {
                concurrency: tests.len().max(1),
                timeout: crate::resilience::TRY_TIMEOUT,
                probe_url: inner.settings.probe_url.clone(),
                shaping: shaping(&inner.settings),
                ..TestOptions::default()
            };
            (tests, opts, inner.settings.probe_url.clone())
        };
        let mut ok = std::collections::HashSet::new();
        if !tests.is_empty()
            && let Ok((_, bin)) = self.cores.active_binary()
        {
            let _ = tester::real_delay_all(&bin, &tests, &opts, &CancellationToken::new(), |r| {
                if matches!(r.outcome, Outcome::Ok { .. }) {
                    ok.insert(r.id.clone());
                }
            })
            .await;
        }
        for p in tests.iter().filter(|p| ok.contains(&p.id)) {
            if let Some(id) = entries::tested_other_way(&p.id).filter(|id| !ok.contains(*id))
                && let Some(server) = names.get(id)
            {
                self.set_split(server, entries::way_of(p)).await;
            }
        }
        let works = |id: &str| ok.contains(id) || tests.iter().any(|p| ok.contains(&p.id) && entries::tested_other_way(&p.id) == Some(id));
        let online = order.iter().any(|id| !tests.iter().any(|p| p.id == *id)) && crate::diagnose::run(&probe).await != crate::diagnose::Diagnosis::Offline;
        order.into_iter().filter(|id| works(id) || online && !tests.iter().any(|p| p.id == *id)).collect()
    }

    /// Tries the server that dropped, then with automatic recovery on its group and another group's best, waiting
    /// longer before each round. The service looks server names up itself while it blocks, so a server given
    /// by name still works. Once `out` ends the tries, it gives the connect generation they belong to.
    async fn retry_until_on(self: &Arc<Self>, id: String, this: &VpnRetry, out: &CancellationToken) -> Option<u64> {
        use std::sync::atomic::Ordering::SeqCst;
        if !self.blocked.load(SeqCst) && self.may_retry(this).await.is_some() {
            self.broadcast_state().await;
            let name = self.inner.lock().await.profiles.iter().find(|p| p.id == id).map(|p| p.name.clone());
            let detail = "It couldn't start again, so apps go online without the VPN. TunRay keeps trying to turn it back on.";
            self.notice_full("error", "VPN mode is off", Some(detail.into()), Some("vpn_retrying"), name, None);
        }
        let mut tried = Default::default();
        for round in 0u32.. {
            tokio::select! {
                biased;
                () = this.end.cancelled() => return None,
                () = out.cancelled() => return self.may_retry(this).await,
                () = tokio::time::sleep(blocked_retry_wait(round)) => {}
            }
            self.may_retry(this).await?;
            let blocked = self.blocked.load(SeqCst);
            let (order, names) = {
                let inner = self.inner.lock().await;
                let dropped = inner.profiles.iter().find(|p| p.id == id)?;
                let judge = self.judge(&inner, Some(dropped));
                let needs = |p: &Profile| udp::needs_udp(&inner.ready(p));
                let udp = crate::resilience::Udp { needs: &needs, gone: inner.udp_gone() };
                // Only the group in the first round: the drop may have been a short one.
                let near = |p: &Profile| round > 0 || udp.gone || p.group == dropped.group;
                let allowed: Vec<Profile> = inner.profiles.iter().filter(|p| p.id != id && near(p) && judge.untested(p)).cloned().collect();
                let order = if inner.settings.auto_switch { crate::resilience::fallback_order(dropped, &allowed, &last_tests(&inner.results), &mut tried, &udp, 4) } else { vec![id.clone()] };
                let names: HashMap<String, Profile> = inner.profiles.iter().map(|p| (p.id.clone(), p.clone())).collect();
                (order, names)
            };
            let order = if blocked { order } else { self.answering(order, &names).await };
            // Counts as a recovery, so each failed try goes to the log instead of a notice.
            if !blocked && self.rescuing.load(SeqCst) || self.recovering.swap(true, SeqCst) {
                continue;
            }
            let mut back = None;
            this.trying.store(true, SeqCst);
            for candidate in order {
                if out.is_cancelled() {
                    break;
                }
                let Some(after) = self.may_retry(this).await else { break };
                if self.connect_wait_after(candidate.clone(), true, Some(after)).await && (blocked || self.stays_on(this).await) {
                    back = Some(candidate);
                    break;
                }
            }
            self.recovering.store(false, SeqCst);
            // Something else connected or disconnected during the try.
            let over = {
                let inner = self.inner.lock().await;
                this.trying.store(false, SeqCst);
                this.end.is_cancelled() || back.is_none() && inner.phase == ConnPhase::On
            };
            if over {
                return None;
            }
            let unblocked = if blocked { ", so traffic is no longer blocked" } else { "" };
            let name = |i: &str| names.get(i).map(|p| p.name.clone()).unwrap_or_else(|| "the server".into());
            match back {
                Some(c) if c == id => {
                    self.notice("info", "Reconnected", Some(format!("VPN mode runs again through {}{unblocked}", name(&c))));
                    return None;
                }
                Some(c) => {
                    if let (Some(from), Some(to)) = (names.get(&id), names.get(&c)) {
                        self.note_auto(Some(from), &to.id);
                        self.note_recovery_move(from, to);
                    }
                    self.notice("warning", format!("Switched to {}", name(&c)), Some(format!("{} didn't start again. VPN mode runs through {}{unblocked}", name(&id), name(&c))));
                    return None;
                }
                None if blocked => self.push_log("warning", "app", format!("VPN mode didn't start again (try {}). Traffic stays blocked, and TunRay tries again", round + 1)),
                None if self.may_retry(this).await.is_some() => {
                    self.push_log("warning", "app", format!("VPN mode is still off (try {}). Apps go online without it, and TunRay tries again", round + 1))
                }
                None => return None,
            }
        }
        None
    }

    /// Whether VPN mode still runs once the check after going live had its time. A start that keeps failing there then
    /// waits longer each round.
    async fn stays_on(&self, this: &VpnRetry) -> bool {
        let end = tokio::time::Instant::now() + LATE_CHECK;
        while tokio::time::Instant::now() < end {
            if this.end.is_cancelled() || self.inner.lock().await.phase != ConnPhase::On {
                return false;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
        true
    }

    async fn on_svc_event(self: &Arc<Self>, ev: vpn_svc::proto::Event) {
        match ev {
            vpn_svc::proto::Event::Log { line } => self.on_core_line(line).await,
            vpn_svc::proto::Event::Status { status } => {
                let stage = status.stage.filter(|_| status.phase == vpn_svc::proto::Phase::Starting).map(start_stage);
                let changed = {
                    let mut now = self.start_stage.lock().unwrap_or_else(|e| e.into_inner());
                    // The service knows nothing of the ways tried here after its start failed.
                    *now != Some(StartStage::PastFilter) && std::mem::replace(&mut *now, stage) != stage
                };
                let blocked = status.blocking;
                if self.set_blocked(blocked) || changed {
                    self.broadcast_state().await;
                }
                if blocked {
                    self.confirm_block();
                }
                if !status.running && status.phase == vpn_svc::proto::Phase::Idle {
                    // A check that failed while the network changed says nothing about the server, so it starts again.
                    let moved = self.net_moves.load(std::sync::atomic::Ordering::SeqCst) != self.vpn_moves.load(std::sync::atomic::Ordering::SeqCst);
                    let quick_failed = !moved && status.error.as_deref().is_some_and(|e| e.starts_with(vpn_svc::proto::QUICK_CHECK_FAILED));
                    // An OpenVPN tunnel that passed nothing next to another VPN may be that VPN's filters, so the
                    // notice names it and the server's result is kept.
                    let other_vpn = if quick_failed && status.error.as_deref().and_then(cause_of) == Some("ovpn_no_traffic") { other_vpn_label().await } else { None };
                    let (dropped, back) = {
                        let mut inner = self.inner.lock().await;
                        let was = (inner.phase == ConnPhase::On).then(|| inner.vpn.take()).flatten();
                        let prev = inner.vpn_prev.take();
                        if was.is_some() {
                            inner.phase = ConnPhase::Off;
                            inner.since = None;
                        }
                        let back = match (&was, quick_failed) {
                            (Some((p, _)), true) => {
                                // A fault on this PC (adapter, firewall, lookups) says nothing about the server.
                                if !status.error.as_deref().is_some_and(local_failure) && other_vpn.is_none() {
                                    let e = inner.results.entry(p.id.clone()).or_default();
                                    let dns = status.error.as_deref().is_some_and(|e| cause_of(e) == Some("server_dns"));
                                    e.real = Some(LastResult::Failed { reason: if dns { server_dns_reason() } else { "It stopped answering".into() } });
                                    e.tested_at = Some(now_ms());
                                    inner.learned(&p.id, udp::Seen::Failed);
                                }
                                prev.and_then(|id| inner.profiles.iter().find(|x| x.id == id).map(|x| (x.id.clone(), x.name.clone())))
                            }
                            _ => None,
                        };
                        (was, back)
                    };
                    if let (Some((p, _)), true) = (&dropped, quick_failed) {
                        let why = plain_error(status.error.as_deref().unwrap_or_default());
                        let here = status.error.as_deref().is_some_and(local_failure);
                        self.push_log("error", "app", format!("{} didn't answer after VPN mode went live: {}", p.name, status.error.as_deref().unwrap_or_default()));
                        let firewall = status.error.as_deref().is_some_and(|e| e.contains(vpn_svc::proto::FIREWALL_BLOCKED));
                        // VPN mode really went off, so that's told during a recovery too. Only the loop that starts it again
                        // has said so already.
                        let tell = self.vpn_retry().is_none();
                        let stopped = if firewall { "A firewall blocks VPN mode" } else { "VPN mode stopped" };
                        match back {
                            Some((id, name)) if let Some(vpn) = &other_vpn => {
                                self.other_vpn_failure("switch_failed", p.name.clone(), Some(name.clone()), format!("{} didn't answer", p.name), format!("Back on {name}. {why}"), vpn, tell);
                                self.queue(id).await;
                            }
                            None if let Some(vpn) = &other_vpn => {
                                self.other_vpn_failure("connect_failed", p.name.clone(), None, format!("Couldn't connect to {}", p.name), why, vpn, tell);
                                self.retry_vpn(blocked, p.id.clone());
                            }
                            Some((id, name)) => {
                                let title = if here { stopped.to_string() } else { format!("{} didn't answer", p.name) };
                                let check = self.failure(if here { "vpn_failed" } else { "switch_failed" }, p.name.clone(), Some(name.clone()), title, format!("Back on {name}. {why}"), tell);
                                self.queue_after(check, id).await;
                            }
                            None if here => {
                                self.failure("vpn_failed", p.name.clone(), None, stopped.to_string(), why, tell);
                                self.retry_vpn(blocked, p.id.clone());
                            }
                            None => {
                                let check = self.failure("connect_failed", p.name.clone(), None, format!("Couldn't connect to {}", p.name), why.clone(), tell);
                                self.after_failed_connect(p, &why, check, self.picked_itself(self.conn_gen.load(std::sync::atomic::Ordering::SeqCst)));
                                self.retry_vpn(blocked, p.id.clone());
                                self.scout_after_failed_connect(p, status.error.as_deref().unwrap_or_default());
                            }
                        }
                        self.broadcast_state().await;
                    } else if let Some((p, _)) = &dropped {
                        let error = status.error.unwrap_or_else(|| "The engine behind it stopped".into());
                        if blocked {
                            let title = "VPN mode dropped, so traffic is blocked".to_string();
                            self.push_log("error", "app", format!("{title}: {error}"));
                            let _ = self.events.send(Event::Notice {
                                level: "error".into(),
                                title,
                                detail: Some(error.clone()),
                                kind: Some("kill_switch_blocking".into()),
                                server: Some(p.name.clone()),
                                kept: None,
                                diagnosis: None,
                                amount: None,
                                cause: cause_of(&error).map(str::to_string),
                                other_vpn: None,
                                tried_ways: false,
                            });
                            self.retry_vpn(true, p.id.clone());
                        } else {
                            // The user didn't end it: a disconnect takes the session away before the service stops it.
                            self.keep_vpn.store(true, std::sync::atomic::Ordering::SeqCst);
                            self.push_log("error", "app", format!("VPN mode stopped: {error}"));
                            self.notice_full("error", "VPN mode stopped", Some(error.clone()), None, None, cause_of(&error));
                            let kill = self.inner.lock().await.settings.kill_switch;
                            if kill && self.starts_at_once() {
                                // The block went with the session. A start puts it back before anything else, so it runs at once.
                                self.queue(p.id.clone()).await;
                                return;
                            }
                            self.retry_vpn_with(false, kill, p.id.clone());
                        }
                        self.broadcast_state().await;
                    }
                }
            }
        }
    }

    pub async fn set_vpn_mode(self: &Arc<Self>, enabled: bool) -> Result<()> {
        if enabled {
            let blocked = self.inner.lock().await.conflicts.iter().find(|c| c.blocks_tun).map(|c| c.name.clone());
            if let Some(name) = blocked {
                bail!("Another VPN ({name}) is active. Turn it off to use VPN mode, or use App ports or Whole PC.");
            }
            self.svc_call(vpn_svc::proto::Request::Hello).await?;
        }
        let action = {
            let mut inner = self.inner.lock().await;
            let was = inner.settings.vpn_mode;
            inner.settings.vpn_mode = enabled;
            if enabled {
                inner.vpn_service = "ready";
                if inner.session.is_some() {
                    self.may_take_over();
                }
            } else {
                self.keep_vpn.store(false, std::sync::atomic::Ordering::SeqCst);
                self.note_off();
                self.end_vpn_retry();
            }
            self.persist_later(&inner, &[SETTINGS]);
            let i = &*inner;
            let ovpn = |id: &str| i.profiles.iter().any(|p| p.id == id && matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }));
            let action =
                vpn_mode_action(enabled, was, i.phase == ConnPhase::Connecting, i.target.as_deref(), i.session.as_ref().map(|s| s.profile.id.as_str()), i.vpn.as_ref().map(|v| v.0.id.as_str()), ovpn);
            if let ModeAction::AfterConnect(id) = &action {
                inner.queued = Some(id.clone());
                inner.queued_reopen = true;
            }
            if was != enabled {
                self.push_log("info", "app", format!("VPN mode turned {}", if enabled { "on" } else { "off" }));
            }
            action
        };
        match action {
            ModeAction::EndOpenVpn => {
                // An OpenVPN server can't carry on as a proxy, so leaving VPN mode ends the connection.
                self.disconnect().await?;
                self.notice("info", "Disconnected", Some("VPN mode was turned off, and OpenVPN servers work in VPN mode only".into()));
            }
            ModeAction::Reopen(id) => self.connect(id, true).await?,
            ModeAction::AfterConnect(_) | ModeAction::Nothing => {}
        }
        // The kill switch is for VPN mode only, so leaving VPN mode lifts its block.
        if !enabled && self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            self.svc_stop().await?;
            if !self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
                self.notice("info", "Traffic is no longer blocked", Some("VPN mode was turned off, and the kill switch works in VPN mode only".into()));
            }
        }
        self.broadcast_state().await;
        Ok(())
    }

    /// A proxy session keeps running until VPN mode is up, and stays if it doesn't come up. A running VPN-mode session
    /// isn't stopped first either: the service replaces it in one step, without the settle time a full stop needs.
    async fn connect_vpn(self: &Arc<Self>, profile: Profile, mut current: Option<Session>, routing: Routing, reopen: bool, generation: u64) {
        let prev = match &current {
            Some(s) => Some(s.profile.id.clone()),
            None => self.inner.lock().await.vpn.as_ref().map(|(p, _)| p.id.clone()),
        };
        let settings = self.inner.lock().await.settings.clone();
        let (dns, probe) = (settings.vpn_dns.clone(), settings.probe_url.clone());
        // Asked each time, since the service can be updated while the engine runs.
        let shaped = needs_finalmask(&vpn_core::antifilter::with_shaping(&profile, &shaping(&settings)));
        let decoy = vpn_core::decoy::needed(&profile);
        let version =
            if settings.kill_switch || shaped || decoy || is_proxy_server(&profile) || needs_masque_service(&profile) || (settings.fragment && vpn_core::antifilter::fragment_applies(&profile)) {
                self.svc_call(vpn_svc::proto::Request::Hello).await.and_then(|v| Ok(serde_json::from_value::<vpn_svc::proto::Hello>(v)?.version)).map_err(|e| format!("{e:#}"))
            } else {
                Ok(vpn_svc::proto::PROTOCOL_VERSION)
            };
        let (kill, fragment) = match version {
            Ok(v) if shaped && v < vpn_svc::proto::FINALMASK_VERSION => {
                let e = format!("{FINALMASK_OLD_SERVICE}. Reinstall TunRay to update it.");
                (Err(e.clone()), Err(e))
            }
            Ok(v) if decoy && v < vpn_svc::proto::DECOY_VERSION => {
                let e = format!("{DECOY_OLD_SERVICE}. Reinstall TunRay to update it.");
                (Err(e.clone()), Err(e))
            }
            Ok(v) => (proxy_server_check(&profile, v).and_then(|_| kill_options(&settings, v)), fragment_for_start(&settings, &profile, v)),
            Err(e) => (Err(e.clone()), Err(e)),
        };
        // A refused split stops the start the same way a refused kill switch does.
        let (kill, fragment) = match (kill, fragment) {
            (Ok(k), Ok(f)) => (Ok(k), f),
            (Err(e), _) | (_, Err(e)) => (Err(e), None),
        };
        if let Ok(k) = &kill {
            self.take_over(&profile, *k).await;
            // A disconnect or another pick came in meanwhile. The disconnect lifts the block itself.
            if self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
                if let Some(s) = current {
                    s.stop().await;
                }
                return;
            }
        }
        // The other VPN's adapter name, which a start binds to, and the name the user knows it by.
        let (other, other_label) = tokio::task::spawn_blocking(|| {
            let adapters = vpn_core::netenv::adapters().ok()?;
            let name = vpn_core::netenv::other_vpn(&adapters)?;
            let label = adapters.iter().find(|a| a.name == name).map(vpn_core::netenv::vpn_label).unwrap_or_else(|| name.clone());
            Some((name, label))
        })
        .await
        .ok()
        .flatten()
        .unzip();
        // With another VPN on, go the way the last test proved: the real adapter only if the server answered there
        // while that VPN was up, otherwise through the VPN, whose kill switch may block the real adapter. The other
        // way is the fallback.
        let direct = self.inner.lock().await.results.get(&profile.id).is_some_and(|r| r.direct_around_vpn);
        // OpenVPN picks its own route to its server. Chaining through another VPN's adapter is Xray only.
        let is_ovpn = matches!(profile.protocol, vpn_core::model::Protocol::OpenVpn { .. });
        // The kill switch can't chain through another VPN: the service refuses it, and says so.
        let first = if direct || is_ovpn || matches!(kill, Ok(Some(_))) { None } else { other.clone() };
        // The default fingerprint and F&F go into the copy sent to the service, so the service needs no setting for them.
        let wire = match &kill {
            Ok(_) => plain_sign_in(&profile).map(|p| vpn_core::antifilter::with_shaping(&p, &shaping(&settings))),
            Err(e) => Err(anyhow::anyhow!("{e}")),
        };
        let kill = kill.ok().flatten();
        // Next to another VPN, Xray servers take the full check so its firewall gets named. An OpenVPN server that just
        // connected alongside it has already shown it gets through.
        let fresh = if other.is_none() || is_ovpn { self.fresh_result(&profile.id).await } else { None };
        // A running App ports connection stays if VPN mode fails, and next to another VPN a failed adapter check can
        // still try the other way past it, so those starts check everything before going live. Other starts go live
        // once the server answers and check the adapter right after.
        let check_first = current.is_some() || other.is_some();
        let start = |wire: &Profile, interface: Option<String>| vpn_svc::proto::Request::Start {
            profile: Box::new(wire.clone()),
            routing: routing.clone(),
            dns: Some(dns.clone()),
            mtu: None,
            probe: Some(probe.clone()),
            interface,
            quick: fresh.is_some(),
            check_first,
            kill_switch: kill,
            fragment: fragment.clone(),
        };
        let blocked = |r: &Result<serde_json::Value>| r.as_ref().is_err_and(|e| format!("{e:#}").contains(vpn_svc::proto::FIREWALL_BLOCKED));
        // A running session takes the new server inside its Xray: the adapter, its routes and DNS stay, so apps see no
        // change of network and nothing leaves outside the tunnel in between.
        let live = self.inner.lock().await.vpn.as_ref().map(|(p, _)| p.clone());
        let fresh_start = self.fresh_start.swap(false, std::sync::atomic::Ordering::SeqCst);
        let raced = self.proven(&profile.id);
        let (mut swapped, mut swap_refused) = (false, false);
        let mut result = Err(anyhow::anyhow!("not started"));
        if !fresh_start
            && current.is_none()
            && other.is_none()
            && let (Some(l), Ok(w)) = (&live, &wire)
            && vpn_core::xray::config::swappable(l)
            && vpn_core::xray::config::swappable(&profile)
            && self.service_version().await.is_some_and(|v| v >= vpn_svc::proto::SWAP_VERSION)
        {
            let moved = l.id != profile.id || self.heal.swap(false, std::sync::atomic::Ordering::SeqCst);
            let req = vpn_svc::proto::Request::SwapServer { profile: Box::new(self.pinned(w)), probe: Some(probe.clone()), fragment: fragment.clone(), check: raced.is_none(), reset: moved };
            match self.svc_call(req).await {
                Ok(v) => {
                    swapped = true;
                    result = Ok(v);
                }
                Err(e) if format!("{e:#}").contains(vpn_svc::proto::SWAP_NO_ANSWER) => {
                    swap_refused = true;
                    result = Err(e);
                }
                Err(e) => self.push_log("info", "app", format!("VPN mode starts again for this server: {e:#}")),
            }
        }
        if !swapped && !swap_refused {
            result = match &wire {
                Ok(w) => self.svc_call(start(w, first.clone())).await,
                Err(e) => Err(anyhow::anyhow!("{e:#}")),
            };
        }
        // Both ways send apps' traffic through TunRay's adapter, so a firewall that refused one refuses the other.
        if result.is_err()
            && !swap_refused
            && !blocked(&result)
            && !is_ovpn
            && kill.is_none()
            && let Ok(w) = &wire
            && let Some(name) = other.clone()
            && self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation
        {
            let second = if first.is_some() { None } else { Some(name.clone()) };
            let how = if second.is_some() { format!("through {name}") } else { format!("around {name}") };
            self.push_log("info", "app", format!("VPN mode didn't start that way, trying {how}"));
            result = self.svc_call(start(w, second)).await;
        }
        if let Err(e) = &result
            && wire.is_ok()
            && !is_ovpn
            && let Some(way) = self.way_past(&profile.id, generation, &format!("{e:#}")).await
        {
            // Unless the live server stayed, there is no session left to change in place.
            if !swap_refused {
                self.fresh_start.store(true, std::sync::atomic::Ordering::SeqCst);
            }
            return self.clone().connect_vpn_again(way, current, routing, reopen, generation).await;
        }
        if self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
            // A newer VPN-mode connect replaces this session itself, and a Stop sent now would land after its
            // Start and tear it down. Otherwise nothing else will remove this adapter.
            let newer_vpn = {
                let inner = self.inner.lock().await;
                inner.settings.vpn_mode && inner.phase == ConnPhase::Connecting
            };
            if result.is_ok() && !newer_vpn {
                let _ = self.svc_call(vpn_svc::proto::Request::Stop).await;
            }
            if let Some(s) = current {
                s.stop().await;
            }
            return;
        }
        match result {
            Ok(st) => {
                self.set_blocked(st.get("blocking").and_then(serde_json::Value::as_bool).unwrap_or(false));
                let checked = st.get("verified_ms").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
                let ms = match (swapped, raced) {
                    (true, Some(ms)) => ms,
                    (true, None) => checked,
                    _ => fresh.unwrap_or(checked),
                };
                if let Some(s) = current.take() {
                    let _ = self.sysproxy.restore();
                    s.stop().await;
                }
                {
                    let mut inner = self.inner.lock().await;
                    inner.vpn = Some((profile.clone(), ms));
                    self.vpn_moves.store(self.net_moves.load(std::sync::atomic::Ordering::SeqCst), std::sync::atomic::Ordering::SeqCst);
                    self.note_on(&profile.id);
                    // A start that checks after going live can still fail, and then goes back to this one.
                    inner.vpn_prev = if !swapped && (fresh.is_some() || !check_first) { prev.filter(|p| *p != profile.id) } else { None };
                    inner.phase = ConnPhase::On;
                    // Another connect brought VPN mode on, so a loop still waiting is over. The next drop starts its own.
                    if self.vpn_retry().is_some_and(|l| !l.trying.load(std::sync::atomic::Ordering::SeqCst)) {
                        self.end_vpn_retry();
                    }
                    inner.target = None;
                    inner.switching_from = None;
                    if !swapped || inner.since.is_none() {
                        inner.since = Some(now_ms());
                    }
                    self.last_switch.store(now_ms(), std::sync::atomic::Ordering::SeqCst);
                    inner.vpn_service = "ready";
                    inner.settings.last_server = Some(profile.id.clone());
                    self.live_under_block.store(kill.is_some(), std::sync::atomic::Ordering::SeqCst);
                    if kill.is_some() {
                        self.keep_vpn.store(false, std::sync::atomic::Ordering::SeqCst);
                    } else if swapped || fresh.is_none() && check_first {
                        self.keep_vpn.store(true, std::sync::atomic::Ordering::SeqCst);
                    } else {
                        self.keep_once_checked(generation);
                    }
                    // The kill switch changed while this start ran, so it starts again with the setting as it is now.
                    let s = &inner.settings;
                    if s.kill_switch.then_some(vpn_svc::proto::KillOptions { allow_lan: s.kill_switch_lan }) != kill {
                        inner.queued = Some(profile.id.clone());
                        inner.queued_reopen = true;
                        self.queue_kick.notify_one();
                    }
                    // A quick start keeps the test's time, so it can't keep itself fresh.
                    if fresh.is_none() || swapped {
                        let openvpn = matches!(profile.protocol, vpn_core::model::Protocol::OpenVpn { .. });
                        record_connected(inner.results.entry(profile.id.clone()).or_default(), ms, openvpn);
                        inner.learned(&profile.id, udp::Seen::Worked);
                    }
                    self.persist_later(&inner, &[RESULTS, SETTINGS]);
                }
                self.broadcast_state().await;
                if !reopen {
                    let shown = shown_ms(&self.inner.lock().await.results, &profile.id, ms);
                    let detail = if fresh.is_some() || shown != ms { format!("VPN mode, {shown} ms in the last test") } else { format!("VPN mode, verified in {ms} ms") };
                    self.notice("success", format!("Connected to {}", profile.name), Some(detail));
                }
                if self.inner.lock().await.settings.routing != routing {
                    self.routing_kick.notify_one();
                }
            }
            Err(e) if swap_refused => {
                // The session never left the server it had.
                let back = live.map(|l| l.name).unwrap_or_else(|| "the server".into());
                {
                    let mut inner = self.inner.lock().await;
                    inner.phase = ConnPhase::On;
                    inner.target = None;
                    inner.switching_from = None;
                    inner.recover_failed_open = true;
                }
                self.push_log("error", "app", format!("Couldn't switch to {}: {e:#}", profile.name));
                self.failure(
                    "switch_failed",
                    profile.name.clone(),
                    Some(back.clone()),
                    format!("{} didn't answer", profile.name),
                    format!("Still connected through {back}. {}", with_known_reason(&profile, plain_error(&format!("{e:#}")))),
                    false,
                );
            }
            Err(e) => {
                // The service's own word on whether the session before this start still runs. It refuses some starts
                // before it touches that one, say next to another VPN with the kill switch on.
                let still_on = current.is_none() && self.svc_call(vpn_svc::proto::Request::Status).await.ok().and_then(|v| v.get("running").and_then(serde_json::Value::as_bool)).unwrap_or(false);
                // A Disconnect or a newer connect came while the service was asked. It has the last word.
                if current.is_none() && self.conn_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
                    return;
                }
                // One this engine knows nothing about would block traffic without a word in the window.
                if still_on && self.inner.lock().await.vpn.is_none() {
                    let _ = self.end_left_session().await;
                }
                let (kept, back, was_live, stays) = {
                    let mut inner = self.inner.lock().await;
                    // The service ended the previous VPN-mode server before starting this one, so that one is started
                    // again. A proxy session never stopped and simply carries on. When the sign-in couldn't even be
                    // prepared or the service refused the start, the previous VPN-mode server still runs as it was.
                    let untouched = still_on && inner.vpn.is_some();
                    let stays = inner.vpn.as_ref().filter(|_| untouched).map(|(p, _)| p.name.clone());
                    let before = if untouched { None } else { inner.vpn.take() };
                    let was_live = before.as_ref().map(|(p, _)| p.id.clone());
                    inner.target = None;
                    inner.switching_from = None;
                    let (kept, back) = match current.take() {
                        None if untouched => {
                            inner.phase = ConnPhase::On;
                            inner.recover_failed_open = true;
                            (None, None)
                        }
                        Some(s) => {
                            let name = s.profile.name.clone();
                            inner.session = Some(s);
                            inner.phase = ConnPhase::On;
                            inner.recover_failed_open = true;
                            (Some(name), None)
                        }
                        None => {
                            inner.phase = ConnPhase::Off;
                            inner.since = None;
                            (None, back_to(before.as_ref().map(|(p, _)| p), &profile))
                        }
                    };
                    (kept, back, was_live, stays)
                };
                if let Some(name) = &kept {
                    self.notice("info", format!("Still connected through {name}"), Some("VPN mode didn't start, so the App ports connection stays on".into()));
                }
                self.push_log("error", "app", format!("VPN mode couldn't start through {}: {e:#}", profile.name));
                let text = format!("{e:#}");
                // Only a refusal Windows reported as a firewall (WSAEACCES) is called one. Other failures on this PC next to
                // another VPN only say that VPN may be the reason, since a slow or failing resolver looks the same.
                let other = !text.contains(vpn_svc::proto::FIREWALL_BLOCKED) && other_label.is_some() && other_vpn_may_block(&text);
                let mut check = if other && let Some(vpn) = other_label.as_ref() {
                    self.other_vpn_failure("vpn_failed", profile.name.clone(), stays.clone(), format!("Couldn't start VPN mode through {}", profile.name), plain_error(&text), vpn, false);
                    None
                } else if text.contains(vpn_svc::proto::FIREWALL_BLOCKED) {
                    // Not the server's fault, so no server diagnosis: the way out is on this PC.
                    let (title, detail) = match &other_label {
                        Some(name) => (
                            format!("{name} blocks VPN mode"),
                            format!(
                                "{name}'s firewall only lets traffic out through its own adapter. To use VPN mode, turn off its firewall or kill switch, or disconnect it. Whole PC and App ports work alongside it."
                            ),
                        ),
                        None => {
                            ("A firewall blocks VPN mode".to_string(), "A firewall or security app on this PC refused traffic through TunRay's adapter. Whole PC and App ports still work.".to_string())
                        }
                    };
                    self.push_log("error", "app", format!("{title}: {detail}"));
                    let _ = self.events.send(Event::Notice {
                        level: "error".into(),
                        title,
                        detail: Some(detail),
                        kind: Some("vpn_blocked".into()),
                        server: other_label.clone(),
                        kept: None,
                        diagnosis: None,
                        amount: None,
                        cause: Some("firewall_blocked".into()),
                        other_vpn: None,
                        tried_ways: false,
                    });
                    None
                } else {
                    // OpenVPN's own reasons say more than a check of the network would.
                    let own = [
                        vpn_svc::proto::OVPN_AUTH_REFUSED,
                        vpn_svc::proto::OVPN_REFUSED_WHY,
                        vpn_svc::proto::OVPN_NEEDS_CODE,
                        vpn_svc::proto::OVPN_TURNED_AWAY,
                        "OpenVPN stopped:",
                        "needs a username and password",
                        "OpenVPN config isn't allowed",
                        "saved password can't be read",
                    ]
                    .iter()
                    .find(|m| text.contains(*m));
                    match own {
                        Some(_) if is_ovpn => {
                            let detail = text.split(" (OpenVPN's last line").next().unwrap_or(&text).to_string();
                            self.notice_full("error", format!("Couldn't start VPN mode through {}", profile.name), Some(detail), Some("vpn_failed"), Some(profile.name.clone()), cause_of(&text));
                            None
                        }
                        _ => self.failure(
                            "vpn_failed",
                            profile.name.clone(),
                            stays.clone(),
                            format!("Couldn't start VPN mode through {}", profile.name),
                            with_known_reason(&profile, plain_error(&format!("{e:#}"))),
                            false,
                        ),
                    }
                };
                // Looks for a way in only when the connection gave up, so not with a server kept or going back, and not
                // when another VPN is the likely reason.
                if kept.is_none() && back.is_none() && stays.is_none() && !other && !text.contains(vpn_svc::proto::FIREWALL_BLOCKED) {
                    self.scout_after_failed_connect(&profile, &text);
                    if let Some(check) = check.take() {
                        self.after_failed_connect(&profile, &text, Some(check), self.picked_itself(generation));
                    }
                }
                // The previous server starts again only after the direct check, which would otherwise run through
                // its tunnel while that comes up, and only if nothing else was asked for meanwhile.
                let going_back = back.is_some();
                if let Some((id, name)) = back {
                    self.notice("info", format!("Going back to {name}"), Some(format!("{} didn't start in VPN mode", profile.name)));
                    self.queue_after(check, id).await;
                }
                // The service keeps the kill switch's block after a failed start. A switch or recovery that failed
                // after VPN mode ran under it is retried in the background, like a drop. A first connect isn't.
                if stays.is_some() {
                    // Nothing dropped, so there's nothing to bring back.
                } else if kill.is_some() {
                    let (kill_now, idle) = {
                        let inner = self.inner.lock().await;
                        (inner.settings.kill_switch, inner.phase == ConnPhase::Off)
                    };
                    if !kill_now && idle && self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
                        // Turned off while this start ran.
                        let _ = self.svc_stop().await;
                    } else if self.live_under_block.load(std::sync::atomic::Ordering::SeqCst) || self.keep_vpn.load(std::sync::atomic::Ordering::SeqCst) {
                        self.retry_vpn(true, was_live.unwrap_or_else(|| profile.id.clone()));
                    }
                } else if kept.is_none() && !going_back {
                    self.retry_vpn(false, was_live.unwrap_or_else(|| profile.id.clone()));
                }
            }
        }
        self.broadcast_state().await;
    }

    /// `connect_vpn` for the same connect, with its server dialled another way. Boxed, since it calls itself.
    fn connect_vpn_again(self: Arc<Self>, way: Profile, current: Option<Session>, routing: Routing, reopen: bool, generation: u64) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(async move { self.connect_vpn(way, current, routing, reopen, generation).await })
    }

    /// Notes that VPN mode works once the check after going live had its time.
    fn keep_once_checked(self: &Arc<Self>, generation: u64) {
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(LATE_CHECK).await;
            let inner = me.inner.lock().await;
            if me.conn_gen.load(std::sync::atomic::Ordering::SeqCst) == generation && inner.phase == ConnPhase::On && inner.vpn.is_some() {
                me.keep_vpn.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        });
    }

    /// On a first connect, a port another app already holds is swapped for a free one instead of failing.
    /// `held_system_port` is the Windows proxy port of the session being replaced, if it has one.
    async fn local_for(&self, system_proxy: bool, connected: bool, held_system_port: Option<u16>) -> (LocalInbound, Tuning) {
        let mut inner = self.inner.lock().await;
        let s = inner.settings.clone();
        let (mut socks, mut http) = (s.socks_port, s.http_port);
        // Switching keeps whatever ports this connection already moved to.
        if connected
            && let Some((asked, used)) = inner.port_fallback
            && asked == (socks, http)
        {
            (socks, http) = used;
        }
        let hidden = cfg!(target_os = "android") && !s.fixed_ports;
        if !connected || hidden && inner.port_fallback.is_none() {
            inner.port_fallback = None;
            let busy = |p: u16| std::net::TcpListener::bind(("127.0.0.1", p)).is_err();
            if (hidden || busy(socks) || busy(http))
                && let Ok(free) = vpn_core::xray::process::free_ports(2)
            {
                if !hidden {
                    self.notice(
                        "warning",
                        "Local ports in use",
                        Some(format!("Port {socks} or {http} is taken by another app, so this connection uses {} and {}. Pick other ports in Settings to keep them fixed.", free[0], free[1])),
                    );
                }
                inner.port_fallback = Some(((socks, http), (free[0], free[1])));
                (socks, http) = (free[0], free[1]);
            }
        }
        let system_port = if system_proxy {
            let lan = s.allow_lan;
            inner.system_port = system_port_for(inner.system_port, held_system_port != inner.system_port, |p| port_taken(lan, p));
            inner.system_port
        } else {
            None
        };
        let local = LocalInbound { socks_port: socks, http_port: http, creds: inner.creds.clone(), system_port, allow_lan: s.allow_lan, auth: s.local_auth };
        #[allow(unused_mut)]
        let mut tuning = Tuning { mux: s.mux, log_level: s.log_level.clone(), shaping: shaping(&s), ..Default::default() };
        #[cfg(target_os = "android")]
        {
            tuning.tun = vpn_core::android::tun().map(|t| vpn_core::xray::config::PhoneTun { mtu: t.mtu, ipv6: t.ipv6 });
        }
        (local, tuning)
    }

    async fn connect_on_launch(self: &Arc<Self>, left: Option<String>) {
        if let Some(name) = left {
            return self.take_over_session(&name).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
        let target = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::Off {
                return;
            }
            let judge = self.judge(&inner, None);
            match inner.settings.connect_on_launch.as_str() {
                "last" => inner.settings.last_server.clone().filter(|id| inner.profiles.iter().any(|p| &p.id == id)).map(|id| (id, false)),
                "fastest" => self.first_pick(&inner, &judge).map(|id| (id, true)),
                _ => None,
            }
        };
        let Some((id, fastest)) = target else { return };
        let done = if fastest { self.connect_auto(id).await } else { self.connect(id, false).await };
        if let Err(e) = done {
            self.notice("error", "TunRay couldn't connect", Some(format!("{e:#}")));
        }
    }

    /// An engine that crashed leaves its VPN-mode session running in the service, with the tunnel and any block it
    /// holds, while this engine starts as off. Connecting to the same server again takes the session over, and the
    /// service keeps any block while it switches. When that can't be done, the session is ended, so the app never shows off while it runs.
    async fn take_over_session(self: &Arc<Self>, name: &str) {
        let id = {
            let inner = self.inner.lock().await;
            if inner.phase != ConnPhase::Off {
                return;
            }
            inner.settings.vpn_mode.then(|| left_server(&inner.profiles, inner.settings.last_server.as_deref(), name)).flatten()
        };
        match id {
            Some(id) => {
                self.push_log("info", "app", format!("VPN mode was still on with {name} from before the engine restarted. Taking it over"));
                let _ = self.connect(id, false).await;
            }
            None => {
                self.push_log("warning", "app", format!("VPN mode was still on with {name} from before the engine restarted. Turning it off"));
                if let Err(e) = self.svc_stop().await {
                    self.push_log("error", "app", format!("Couldn't turn off VPN mode in the service: {e:#}"));
                }
                self.broadcast_state().await;
            }
        }
    }

    /// The random value device ids are made from. It's created the first time a subscription sends one, and stays out
    /// of backups, so another PC gets ids of its own.
    fn device_secret(&self) -> String {
        self.device_secret
            .get_or_init(|| {
                self.store.load::<String>(DEVICE_SECRET, &mut Vec::new()).unwrap_or_else(|| {
                    let s = Credentials::random().pass;
                    let _ = self.store.save(DEVICE_SECRET, &serde_json::to_vec(&s).unwrap_or_default());
                    s
                })
            })
            .clone()
    }

    /// Tries through the live connection first when allowed, then directly, so a blocked provider and a dead server both work.
    pub async fn update_sub(self: &Arc<Self>, id: &str) -> SubUpdate {
        let gone = |name: &str| SubUpdate { id: id.into(), name: name.into(), added: 0, removed: 0, total: 0, error: Some("That subscription no longer exists".into()), filtered: 0 };
        let (mut asked, proxy) = {
            let mut inner = self.inner.lock().await;
            let Some(sub) = inner.subs.iter().find(|s| s.id == id).cloned() else { return gone("") };
            if !inner.updating.insert(id.to_string()) {
                return SubUpdate { id: id.into(), name: sub.name, added: 0, removed: 0, total: 0, error: Some("Already updating".into()), filtered: 0 };
            }
            let proxy = if inner.settings.sub_via_proxy && inner.phase == ConnPhase::On { inner.session.as_ref().map(|s| s.http_url()) } else { None };
            (sub, proxy)
        };
        self.broadcast_state().await;
        // Every route at once, first answer wins: around another VPN through the real adapter, the
        // normal route (through that VPN when it's on), and through TunRay's own connection.
        let iface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        let bound = match (&iface, self.cores.active_binary()) {
            (Some(name), Ok((_, bin))) => vpn_core::xray::process::bound_proxy(&bin, name).await.ok(),
            _ => None,
        };
        let mut routes: Vec<Option<String>> = vec![None];
        routes.extend(bound.as_ref().map(|b| Some(b.url.clone())));
        routes.extend(proxy.map(Some));
        let mut again = false;
        let (text, mut inner, sub) = loop {
            let tries = routes.iter().cloned().map(|p| {
                let (url, ua) = (asked.url.clone(), asked.user_agent.clone());
                let id = if asked.device_id { vpn_core::parse::device_id(&self.device_secret(), &url) } else { None };
                Box::pin(async move { fetch_subscription_meta(&url, p.as_deref(), ua.as_deref(), id.as_deref()).await })
            });
            let text = first_answer(tries).await;
            let mut inner = self.inner.lock().await;
            // The user can rename, edit or remove a subscription while it downloads, so what it's called now counts.
            let Some(now) = inner.subs.iter().find(|s| s.id == id).cloned() else {
                inner.updating.remove(id);
                inner.waiting_subs.remove(id);
                drop(inner);
                self.broadcast_state().await;
                return gone(&asked.name);
            };
            if !again && (&now.url, &now.user_agent, now.device_id) != (&asked.url, &asked.user_agent, asked.device_id) {
                again = true;
                asked = now;
                continue;
            }
            inner.updating.remove(id);
            break (text, inner, now);
        };
        drop(bound);
        let meta = text.as_ref().ok().map(|(_, m)| m.clone());
        let text = text.map(|(t, _)| t);
        // Checked when it was set, so a pattern that fails here can only come from a hand-edited file.
        let filter = subs::NameFilter::parse(sub.filter.as_deref().unwrap_or_default());
        let mut filtered = 0;
        let may_pass = match &text {
            Ok(t) => import_text(t).profiles.is_empty() && (t.trim().is_empty() || vpn_core::parse::empty_list_says(t).is_some()),
            Err(e) => e.downcast_ref::<vpn_core::parse::SubRefused>().is_some_and(|r| r.may_pass()),
        };
        if may_pass {
            inner.waiting_subs.insert(id.to_string());
        } else {
            inner.waiting_subs.remove(id);
        }
        let result = match (text, filter) {
            (_, Err(e)) => Err(e.to_string()),
            (Ok(t), Ok(filter)) => {
                let report = import_text(&t);
                let found = report.profiles.len();
                let (fresh, left) = subs::apply_filter(report.profiles, filter.as_ref());
                filtered = left;
                if found == 0 {
                    Err(if report.skipped.is_empty() { empty_sub(&t) } else { format!("No usable servers in it ({} lines skipped)", report.skipped.len()) })
                } else if fresh.is_empty() {
                    // Kept as they are, so a filter typed wrong doesn't empty the list.
                    Err("None of its servers match the name filter".to_string())
                } else {
                    let live = inner.session.as_ref().map(|s| s.profile.id.clone()).or_else(|| inner.vpn.as_ref().map(|(p, _)| p.id.clone()));
                    let mut fresh = fresh;
                    if let Some(s) = inner.subs.iter_mut().find(|s| s.id == id) {
                        subs::apply_clean(&mut fresh, &mut s.clean);
                    }
                    let before: std::collections::HashSet<String> = inner.profiles.iter().map(|p| p.id.clone()).collect();
                    let m = subs::merge(&mut inner.profiles, &sub.name, fresh, live.as_deref());
                    let ids: std::collections::HashSet<String> = inner.profiles.iter().map(|p| p.id.clone()).collect();
                    inner.results.retain(|k, _| ids.contains(k));
                    let lost = inner.prune_entries(&before);
                    self.tell_bereft(None, &lost);
                    Ok(m)
                }
            }
            (Err(e), _) => Err(match e.downcast_ref::<vpn_core::parse::SubRefused>() {
                Some(refused) => refused.to_string(),
                None => format!("Couldn't download it: {}", plain_error(&format!("{e:#}"))),
            }),
        };
        let out = match result {
            Ok(m) => {
                let meta = meta.unwrap_or_default();
                // A new subscription takes the provider's own title, when it sends one and no other has it.
                let rename = (sub.updated_at.is_none() && sub.name == asked.name)
                    .then(|| meta.title.clone())
                    .flatten()
                    .filter(|t| *t != sub.name && !inner.subs.iter().any(|s| &s.name == t) && !inner.made_group(t));
                if let Some(title) = &rename {
                    inner.profiles.iter_mut().filter(|p| p.group == sub.name).for_each(|p| p.group = title.clone());
                    inner.settings.switching.rename_group(&sub.name, title);
                }
                if let Some(s) = inner.subs.iter_mut().find(|s| s.id == id) {
                    s.updated_at = Some(now_ms());
                    s.error = None;
                    s.meta = meta;
                    if let Some(title) = &rename {
                        s.name = title.clone();
                    }
                }
                SubUpdate { id: id.into(), name: rename.unwrap_or_else(|| sub.name.clone()), added: m.added, removed: m.removed, total: m.total, error: None, filtered }
            }
            Err(e) => {
                if let Some(s) = inner.subs.iter_mut().find(|s| s.id == id) {
                    s.error = Some(e.clone());
                }
                SubUpdate { id: id.into(), name: sub.name.clone(), added: 0, removed: 0, total: 0, error: Some(e), filtered }
            }
        };
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        self.check_sub_limits().await;
        out
    }

    pub async fn update_subs(self: &Arc<Self>, ids: Option<Vec<String>>) -> Vec<SubUpdate> {
        let ids = match ids {
            Some(ids) => ids,
            None => self.inner.lock().await.subs.iter().map(|s| s.id.clone()).collect(),
        };
        futures::future::join_all(ids.iter().map(|id| self.update_sub(id))).await
    }

    /// Warns once per run when a subscription is about to expire or has used most of its traffic.
    async fn check_sub_limits(self: &Arc<Self>) {
        let found: Vec<(String, String, subs::Limit)> = {
            let inner = self.inner.lock().await;
            let now = now_ms() / 1000;
            inner.subs.iter().flat_map(|s| subs::limits(&s.meta, now).into_iter().map(move |l| (s.id.clone(), s.name.clone(), l))).collect()
        };
        for (id, name, limit) in found {
            let (kind, amount, text) = match limit {
                subs::Limit::Expiring(days) => ("sub_expiring", days, format!("{name} expires in {days} days")),
                subs::Limit::Quota(pct) => ("sub_quota", pct, format!("{name} has used {pct}% of its traffic")),
            };
            let first = self.warned.lock().map(|mut w| w.insert(format!("{id}:{kind}"))).unwrap_or(false);
            if first {
                self.push_log("warning", "app", text.clone());
                let _ = self.events.send(Event::Notice {
                    level: "warning".into(),
                    title: text,
                    detail: None,
                    kind: Some(kind.into()),
                    server: Some(name),
                    kept: None,
                    diagnosis: None,
                    amount: Some(amount),
                    cause: None,
                    other_vpn: None,
                    tried_ways: false,
                });
            }
        }
    }

    async fn auto_update_subs(self: &Arc<Self>) {
        self.check_sub_limits().await;
        // Nothing gets out while the kill switch blocks, so the update would only fail.
        if self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let due: Vec<String> = {
            let inner = self.inner.lock().await;
            let hours = inner.settings.sub_auto_hours as u64;
            if hours == 0 || inner.on_dns() {
                return;
            }
            let now = now_ms();
            // A provider's own interval wins when it sends one.
            inner.subs.iter().filter(|s| s.auto && s.updated_at.is_none_or(|t| now.saturating_sub(t) >= s.meta.update_hours.map_or(hours, u64::from) * 3_600_000)).map(|s| s.id.clone()).collect()
        };
        for id in due {
            let before = self.inner.lock().await.subs.iter().find(|s| s.id == id).and_then(|s| s.error.clone());
            let u = self.update_sub(&id).await;
            match u.error {
                // Said once, not at every try.
                e @ Some(_) if e == before => {}
                None if u.added + u.removed > 0 => self.push_log("info", "app", format!("Updated {}: {} new, {} gone", u.name, u.added, u.removed)),
                None => {}
                Some(e) => self.push_log("warning", "app", format!("Couldn't update {}: {e}", u.name)),
            }
        }
    }

    pub async fn edit_sub(self: &Arc<Self>, id: String, name: Option<String>, url: Option<String>, auto: Option<bool>, options: SubOptions) -> Result<()> {
        // Checked before anything changes, so a bad pattern leaves the rest of the edit undone too.
        let user_agent = options.user_agent.as_deref().map(subs::check_user_agent).transpose().map_err(anyhow::Error::msg)?;
        if let Some(f) = &options.filter {
            subs::NameFilter::parse(f).map_err(anyhow::Error::msg)?;
        }
        let mut inner = self.inner.lock().await;
        let taken: Vec<String> = inner.subs.iter().filter(|s| s.id != id).map(|s| s.name.clone()).collect();
        let Some(i) = inner.subs.iter().position(|s| s.id == id) else { bail!("That subscription no longer exists") };
        let entry = match options.entry.as_deref().map(str::trim) {
            None => None,
            Some("") => Some(None),
            Some(e) => {
                let group = &inner.subs[i].name;
                let p = inner.profiles.iter().find(|p| p.id == e).context("That entry server is no longer in your list")?;
                if &p.group == group {
                    bail!("Pick a server from outside this subscription as its entry");
                }
                if matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }) {
                    bail!("An OpenVPN server can't be an entry for other servers");
                }
                if vpn_core::chain::own(p).is_some() || inner.subs.iter().any(|s| s.name == p.group && s.entry.is_some()) {
                    bail!("That server has an entry server of its own. Pick one without.");
                }
                Some(Some(e.to_string()))
            }
        };
        if let Some(name) = name.map(|n| n.trim().to_string()) {
            if name.is_empty() || name.len() > 80 {
                bail!("Give the subscription a name of up to 80 characters");
            }
            if taken.contains(&name) {
                bail!("Another subscription already has that name");
            }
            if name != inner.subs[i].name && inner.made_group(&name) {
                bail!("There is already a group with that name");
            }
            let old = std::mem::replace(&mut inner.subs[i].name, name.clone());
            inner.profiles.iter_mut().filter(|p| p.group == old).for_each(|p| p.group = name.clone());
            inner.settings.switching.rename_group(&old, &name);
        }
        if let Some(url) = url.map(|u| u.trim().to_string()) {
            if !(url.starts_with("https://") || url.starts_with("http://")) {
                bail!("A subscription address starts with https:// or http://");
            }
            inner.subs[i].url = url;
        }
        if let Some(auto) = auto {
            inner.subs[i].auto = auto;
        }
        if let Some(ua) = user_agent {
            inner.subs[i].user_agent = ua;
        }
        if let Some(f) = options.filter {
            inner.subs[i].filter = Some(f.trim().to_string()).filter(|f| !f.is_empty());
        }
        if let Some(e) = entry {
            inner.subs[i].entry = e;
        }
        if let Some(on) = options.device_id {
            inner.subs[i].device_id = on;
        }
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn remove_sub(self: &Arc<Self>, id: String, servers: bool) -> Result<()> {
        let name = {
            let mut inner = self.inner.lock().await;
            let Some(s) = inner.subs.iter().find(|s| s.id == id).cloned() else { bail!("That subscription no longer exists") };
            inner.subs.retain(|x| x.id != id);
            self.persist(&inner);
            s.name
        };
        if servers {
            let ids: Vec<String> = self.inner.lock().await.profiles.iter().filter(|p| p.group == name).map(|p| p.id.clone()).collect();
            self.remove(ids).await?;
        } else {
            self.broadcast_state().await;
        }
        Ok(())
    }

    /// The certificate the server shows now, for the user to confirm before it's trusted. It connects only to that
    /// server, the same address and name its link gives.
    pub async fn cert_fingerprint(self: &Arc<Self>, id: String) -> Result<serde_json::Value> {
        let p = self.inner.lock().await.profiles.iter().find(|p| p.id == id).cloned().context("That server no longer exists")?;
        if !vpn_core::certpin::can_pin(&p) && !vpn_core::certpin::user_pinned(&p) {
            bail!("Only TLS servers whose link turns certificate checks off can be trusted this way");
        }
        if self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            bail!("The kill switch blocks traffic right now, so the server can't be reached");
        }
        if vpn_core::chain::entry_of(&self.inner.lock().await.ready(&p)).is_some() {
            bail!("This server is reached through an entry server, so its certificate can't be read from here");
        }
        let sha256 = vpn_core::certpin::fetch_sha256(&p, std::time::Duration::from_secs(8)).await?;
        self.push_log("info", "app", format!("Read the certificate of {}", p.name));
        Ok(serde_json::json!({ "sha256": sha256 }))
    }

    /// Tests the server at random Cloudflare addresses and returns the ones it worked at, fastest first.
    pub async fn scan_clean_ips(self: &Arc<Self>, id: String) -> Result<Vec<serde_json::Value>> {
        use vpn_core::cfscan;
        let (tries, opts) = {
            let inner = self.inner.lock().await;
            if inner.testing.as_ref().is_some_and(|t| t.background.is_none()) {
                bail!("Wait for the test to finish, then try again");
            }
            let p = inner.profiles.iter().find(|p| p.id == id).context("That server no longer exists")?;
            let live = inner.session.as_ref().is_some_and(|s| s.profile.id == id) || inner.vpn.as_ref().is_some_and(|(v, _)| v.id == id) || inner.target.as_deref() == Some(id.as_str());
            if live {
                bail!("Disconnect from this server before you change its link");
            }
            let domain = cfscan::fronted(p).context("Only TLS servers over WebSocket, gRPC, XHTTP or HTTPUpgrade, on a port Cloudflare serves, can move to another Cloudflare address")?;
            // Behind an entry server, the scan would test from the entry's exit, not from this network.
            if vpn_core::chain::entry_of(&inner.with_entry(p)).is_some() {
                bail!("This server is reached through an entry server, so this network never dials its address");
            }
            let base = inner.ready(p);
            let tries: Vec<(std::net::Ipv4Addr, Profile)> = cfscan::candidates(cfscan::CANDIDATES)
                .into_iter()
                .map(|ip| {
                    let mut q = cfscan::at(&base, ip, &domain);
                    q.id = format!("{}@{ip}", p.id);
                    (ip, q)
                })
                .collect();
            let opts = TestOptions {
                concurrency: inner.settings.test_concurrency.max(16),
                timeout: std::time::Duration::from_secs(inner.settings.test_timeout_secs),
                probe_url: inner.settings.probe_url.clone(),
                shaping: shaping(&inner.settings),
                hold: Some(self.hold_tests.subscribe()),
                // A throttled address answers but stalls, the same as a throttled server.
                flow: inner.settings.check_flow.then(tester::FlowCheck::default),
                ..TestOptions::default()
            };
            (tries, opts)
        };
        let cancel = CancellationToken::new();
        {
            let mut running = self.clean_scan.lock().unwrap_or_else(|e| e.into_inner());
            if running.is_some() {
                bail!("A scan for clean addresses is already running");
            }
            *running = Some(cancel.clone());
        }
        struct Done<'a>(&'a std::sync::Mutex<Option<CancellationToken>>);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                *self.0.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
        }
        let _done = Done(&self.clean_scan);
        if self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            bail!("The kill switch blocks traffic right now, so the server can't be reached");
        }
        let (_, bin) = self.cores.active_binary()?;
        let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        let opts = TestOptions { interface, ..opts };
        let profiles: Vec<Profile> = tries.iter().map(|(_, q)| q.clone()).collect();
        let mut got: Vec<(String, u32)> = Vec::new();
        tester::real_delay_all(&bin, &profiles, &opts, &cancel, |r| {
            // One that only worked through another VPN says nothing about this network.
            if let Outcome::Ok { ms } = r.outcome
                && !r.via_vpn
                && let Some((ip, _)) = tries.iter().find(|(_, q)| q.id == r.id)
            {
                got.push((ip.to_string(), ms));
            }
        })
        .await?;
        got.sort_by_key(|(_, ms)| *ms);
        self.push_log("info", "app", format!("Tried {} Cloudflare addresses: {} worked", tries.len(), got.len()));
        Ok(got.into_iter().take(5).map(|(ip, ms)| serde_json::json!({ "ip": ip, "ms": ms })).collect())
    }

    pub fn cancel_clean_scan(&self) {
        if let Some(c) = self.clean_scan.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            c.cancel();
        }
    }

    /// Moves a server behind Cloudflare to this address, keeping its domain as SNI and Host.
    pub async fn use_clean_ip(self: &Arc<Self>, id: String, ip: String) -> Result<String> {
        let ip: std::net::Ipv4Addr = ip.parse().context("That isn't an IPv4 address")?;
        if !vpn_core::cfscan::in_ranges(ip) {
            bail!("That address isn't one of Cloudflare's");
        }
        self.put_in_place_then(
            &id,
            |old| {
                let domain = vpn_core::cfscan::fronted(old).context("This server isn't reached through a CDN")?;
                Ok(vpn_core::cfscan::at(old, ip, &domain))
            },
            |inner, old, was, new_id| {
                // The scan tested with the server's kept split, so the move keeps it.
                if let Some(split) = was.and_then(|r| r.split) {
                    inner.results.entry(new_id.to_string()).or_default().split = Some(split);
                }
                // Remembered under the provider's id, so the subscription's next update keeps the move.
                if let Some(s) = inner.subs.iter_mut().find(|s| s.name == old.group) {
                    let key = s.clean.iter().find(|(_, c)| c.id == old.id).map(|(k, _)| k.clone()).unwrap_or_else(|| old.id.clone());
                    s.clean.insert(key, subs::CleanIp { ip, id: new_id.to_string() });
                }
            },
        )
        .await
    }

    /// Which services open through this server, from the real adapter when another VPN is on, as tests do.
    pub async fn check_services(self: &Arc<Self>, id: String) -> Result<Vec<tester::ServiceCheck>> {
        let (p, opts) = {
            let inner = self.inner.lock().await;
            let p = inner.profiles.iter().find(|p| p.id == id).context("That server no longer exists")?;
            if matches!(p.protocol, vpn_core::model::Protocol::OpenVpn { .. }) {
                bail!("OpenVPN servers can only be checked once connected");
            }
            let opts = TestOptions { timeout: std::time::Duration::from_secs(inner.settings.test_timeout_secs.max(8)), shaping: shaping(&inner.settings), ..TestOptions::default() };
            (inner.ready(p), opts)
        };
        if self.blocked.load(std::sync::atomic::Ordering::SeqCst) {
            bail!("The kill switch blocks traffic right now, so the server can't be reached");
        }
        let (_, bin) = self.cores.active_binary()?;
        let interface = tokio::task::spawn_blocking(|| vpn_core::netenv::adapters().ok().and_then(|a| vpn_core::netenv::physical_adapter(&a))).await.ok().flatten();
        let opts = TestOptions { interface, ..opts };
        let out = tester::services_of(&bin, &p, &opts, &CancellationToken::new()).await?;
        let opened = out.iter().filter(|c| matches!(c.reach, tester::Reach::Opens { .. })).count();
        self.push_log("info", "app", format!("Checked services through {}: {opened} of {} open", p.name, out.len()));
        Ok(out)
    }

    /// Saves the certificate's SHA-256 as the server's pin. Xray then accepts that certificate and no other.
    pub async fn pin_certificate(self: &Arc<Self>, id: String, sha256: String) -> Result<()> {
        let sha = vpn_core::certpin::normalize_sha256(&sha256).context("That isn't a SHA-256 fingerprint")?;
        let mut inner = self.inner.lock().await;
        // A live connection keeps the old pin until it dials again, so a new one would only look applied.
        if inner.session.as_ref().is_some_and(|s| s.profile.id == id) || inner.vpn.as_ref().is_some_and(|(v, _)| v.id == id) {
            bail!("Disconnect from this server before you trust a new certificate");
        }
        let p = inner.profiles.iter_mut().find(|p| p.id == id).context("That server no longer exists")?;
        if !vpn_core::certpin::can_pin(p) && !vpn_core::certpin::user_pinned(p) {
            bail!("Only TLS servers whose link turns certificate checks off can be trusted this way");
        }
        p.extra.insert("pcs".into(), sha);
        p.extra.insert(vpn_core::certpin::USER_PIN.into(), "1".into());
        let name = p.name.clone();
        // The failure came from the missing pin, so it no longer describes the server.
        if let Some(r) = inner.results.get_mut(&id)
            && matches!(r.real, Some(LastResult::Failed { .. }))
        {
            r.real = None;
        }
        self.persist(&inner);
        drop(inner);
        self.push_log("info", "app", format!("Trusted the certificate of {name}"));
        self.broadcast_state().await;
        Ok(())
    }

    pub async fn rename_server(self: &Arc<Self>, id: String, name: String) -> Result<()> {
        let name = name.trim().to_string();
        if name.is_empty() || name.chars().count() > 120 {
            bail!("Give the server a name of up to 120 characters");
        }
        let mut inner = self.inner.lock().await;
        let p = inner.profiles.iter_mut().find(|p| p.id == id).context("That server no longer exists")?;
        p.name = name.clone();
        if let Some(s) = inner.session.as_mut().filter(|s| s.profile.id == id) {
            s.profile.name = name;
        }
        self.persist(&inner);
        drop(inner);
        self.broadcast_state().await;
        Ok(())
    }

    /// Share links for these servers, in the order of the list.
    pub async fn export_links(&self, ids: Vec<String>) -> ExportedLinks {
        let want: std::collections::HashSet<String> = ids.into_iter().collect();
        let inner = self.inner.lock().await;
        let (pairs, skipped) = vpn_core::share::to_links(inner.profiles.iter().filter(|p| want.contains(&p.id)));
        let (names, links) = pairs.into_iter().unzip();
        ExportedLinks { links, names, skipped }
    }

    /// Gives a server the details of a share link, keeping its name, group and place in the list. Old test results go,
    /// since they were measured with the old details. Returns the server's id, which changes with its details.
    pub async fn replace_server(self: &Arc<Self>, id: String, link: String) -> Result<String> {
        let link = link.trim();
        if link.lines().filter(|l| !l.trim().is_empty()).count() > 1 {
            bail!("Paste one link only");
        }
        let fresh = match vpn_core::parse::parse_link(link) {
            Ok(p) => p,
            Err(e) => {
                self.push_log("warn", "app", format!("Couldn't read the edited link: {e}"));
                bail!("That link can't be read. The Logs page says why.");
            }
        };
        let new_id = self
            .put_in_place(&id, |old| {
                if matches!(old.protocol, vpn_core::model::Protocol::OpenVpn { .. }) {
                    bail!("OpenVPN servers have no link to edit");
                }
                Ok(fresh)
            })
            .await?;
        Ok(new_id)
    }

    /// Gets new WARP keys and adds a WARP server with them. Cloudflare's WARP API is asked directly, and through
    /// the live connection if that fails, since the API is filtered on some networks.
    pub async fn add_warp(self: &Arc<Self>, name: String, options: vpn_core::warp::Options) -> Result<String> {
        let name = name.trim();
        let name = if name.is_empty() { vpn_core::warp::GROUP } else { name };
        if name.chars().count() > 80 {
            bail!("Give the server a name of up to 80 characters");
        }
        if !vpn_core::warp::valid_sni(&options.sni) {
            bail!("The SNI must be a domain name, such as chatgpt.com");
        }
        if !vpn_core::warp::valid_address(&options.address) {
            bail!("The address must be an IP address, such as 188.114.97.7");
        }
        if !options.port_ok() {
            bail!("WARP doesn't answer on that port");
        }
        let keys = self.warp_keys(options.wireguard, true).await?;
        let p = vpn_core::warp::profile(&keys, name, &options);
        let id = p.id.clone();
        self.scout_chosen(std::slice::from_ref(&p));
        let mut inner = self.inner.lock().await;
        if !inner.profiles.iter().any(|x| x.id == id) {
            inner.profiles.push(p);
        }
        self.persist(&inner);
        drop(inner);
        self.push_log("info", "app", format!("Added the WARP server {name} with new keys"));
        self.broadcast_state().await;
        Ok(id)
    }

    /// Changes how a WARP server connects.
    pub async fn edit_warp(self: &Arc<Self>, id: String, options: vpn_core::warp::Options) -> Result<String> {
        if !vpn_core::warp::valid_sni(&options.sni) {
            bail!("The SNI must be a domain name, such as chatgpt.com");
        }
        if !vpn_core::warp::valid_address(&options.address) {
            bail!("The address must be an IP address, such as 188.114.97.7");
        }
        if !options.port_ok() {
            bail!("WARP doesn't answer on that port");
        }
        let id = self.put_in_place(&id, |old| vpn_core::warp::retuned(old, &options).context("That isn't a WARP server")).await?;
        let p = self.inner.lock().await.profiles.iter().find(|p| p.id == id).cloned();
        if let Some(p) = p {
            self.scout_chosen(&[p]);
        }
        Ok(id)
    }

    /// Replaces a saved server with what `next` makes of it, keeping its name and group, and moves what pointed at
    /// its old id to the new one. Refused while the server is in use.
    async fn put_in_place(self: &Arc<Self>, id: &str, next: impl FnOnce(&Profile) -> Result<Profile>) -> Result<String> {
        self.put_in_place_then(id, next, |_, _, _, _| {}).await
    }

    /// The same, then `then` gets the old server, its results and the new id, under the same lock.
    async fn put_in_place_then(self: &Arc<Self>, id: &str, next: impl FnOnce(&Profile) -> Result<Profile>, then: impl FnOnce(&mut Inner, &Profile, Option<Results>, &str)) -> Result<String> {
        let id = id.to_string();
        let mut inner = self.inner.lock().await;
        let i = inner.profiles.iter().position(|p| p.id == id).context("That server no longer exists")?;
        let fresh = next(&inner.profiles[i])?;
        let live = inner.session.as_ref().is_some_and(|s| s.profile.id == id) || inner.vpn.as_ref().is_some_and(|(p, _)| p.id == id);
        let pending = (inner.phase == ConnPhase::Connecting && inner.target.as_deref() == Some(id.as_str())) || inner.queued.as_deref() == Some(id.as_str());
        if live || pending {
            bail!("Disconnect from this server before you change its link");
        }
        if inner.testing.as_ref().is_some_and(|t| t.waiting.contains(&id)) {
            bail!("Wait for the test to finish before you change this server");
        }
        let old = inner.profiles[i].clone();
        let mut next = fresh;
        next.name = old.name.clone();
        next.group = old.group.clone();
        vpn_core::chain::set_own(&mut next, vpn_core::chain::own(&old).as_ref());
        next.id = next.compute_id();
        if next.id != id && inner.profiles.iter().any(|p| p.id == next.id) {
            bail!("That link is already in your list as another server");
        }
        let same = (&next.address, next.port, &next.protocol, &next.transport, &next.security, &next.extra) == (&old.address, old.port, &old.protocol, &old.transport, &old.security, &old.extra);
        if same {
            return Ok(id);
        }
        let new_id = next.id.clone();
        inner.profiles[i] = next;
        let was = inner.results.remove(&id);
        then(&mut inner, &old, was, &new_id);
        if new_id != id {
            if inner.settings.last_server.as_deref() == Some(id.as_str()) {
                inner.settings.last_server = Some(new_id.clone());
            }
            if inner.vpn_prev.as_deref() == Some(id.as_str()) {
                inner.vpn_prev = Some(new_id.clone());
            }
            inner.entry_moved(&id, Some(&new_id));
        }
        self.persist(&inner);
        drop(inner);
        self.push_log("info", "app", format!("Changed the link of {}", old.name));
        if new_id != id {
            let _ = self.events.send(Event::ServerMoved { from: id, to: new_id.clone() });
        }
        self.broadcast_state().await;
        Ok(new_id)
    }

    pub async fn cleanup(&self) {
        self.forget_on();
        let _ = self.sysproxy.restore();
        let blocked = self.blocked.load(std::sync::atomic::Ordering::SeqCst);
        if (self.inner.lock().await.vpn.take().is_some() || blocked)
            && let Some(link) = self.svc.lock().await.clone()
        {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(10), link.call(vpn_svc::proto::Request::Stop)).await;
        }
        let session = self.inner.lock().await.session.take();
        if let Some(s) = session {
            s.stop().await;
        }
        let queued = std::mem::take(&mut *self.queued_saves.lock().unwrap_or_else(|e| e.into_inner()));
        let _ = tokio::time::timeout(std::time::Duration::from_secs(10), futures::future::join_all(queued)).await;
    }
}

async fn import_app(app: String, path: Option<String>) -> Result<ImportReport> {
    tokio::task::spawn_blocking(move || vpn_core::apps::import(&app, path.as_deref().map(std::path::Path::new))).await?
}

pub async fn detect_apps() -> Vec<DetectedApp> {
    let found = tokio::task::spawn_blocking(vpn_core::apps::detect).await.unwrap_or_default();
    found.into_iter().map(|d| DetectedApp { app: d.app.to_string(), name: d.name, path: d.path.display().to_string(), profiles: d.profiles, skipped: d.skipped, note: d.note }).collect()
}

/// Why VPN mode can't reach its service, in words that say what to do.
fn explain_service(state: &vpn_svc::scm::SvcState, err: &anyhow::Error) -> String {
    use vpn_svc::scm::SvcState;
    let in_program_files = std::env::current_exe().ok().is_some_and(|e| vpn_svc::secure::in_program_files(&e));
    #[cfg(not(windows))]
    match state {
        SvcState::NotInstalled if !in_program_files => return "VPN mode needs the installed TunRay. This copy runs without the TunRay service, so it can only use Whole PC and App ports.".into(),
        SvcState::NotInstalled => return "The TunRay service isn't installed. Install TunRay again to add it.".into(),
        SvcState::Stopped { .. } | SvcState::Starting => return "The TunRay service is installed but didn't start. Restart this computer. If that doesn't fix it, install TunRay again.".into(),
        _ => {}
    }
    match state {
        SvcState::NotInstalled if !in_program_files => {
            "VPN mode needs TunRay installed in Program Files, where Windows protects its files. Run the installer again and keep the folder it suggests.".into()
        }
        SvcState::NotInstalled => "The TunRay service isn't installed. Run the TunRay installer again to add it.".into(),
        SvcState::Stopped { exit_code } if *exit_code != 0 => {
            format!("The TunRay service is installed but stopped with Windows error {exit_code} and didn't start again. Restart your PC. If that doesn't fix it, run the installer again.")
        }
        SvcState::Stopped { .. } | SvcState::Starting => "The TunRay service is installed but didn't start. Restart your PC. If that doesn't fix it, run the installer again.".into(),
        SvcState::Running => format!("The TunRay service is running but didn't answer ({err:#}). Try again in a moment."),
        SvcState::Unknown(e) => format!("VPN mode needs the TunRay service, which the installer sets up. Run the installer again to add it. ({e}; {err:#})"),
    }
}

#[cfg(test)]
mod system_port_tests {
    use super::{port_taken, system_port_for};

    #[test]
    fn a_taken_proxy_port_is_replaced_before_a_new_connection_only() {
        let other_app = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = other_app.local_addr().unwrap().port();
        assert!(port_taken(false, p));
        let fresh = system_port_for(Some(p), true, |q| port_taken(false, q)).unwrap();
        assert_ne!(fresh, p);
        assert!(!port_taken(false, fresh));
        assert_eq!(system_port_for(Some(p), false, |q| port_taken(false, q)), Some(p));
        drop(other_app);
        assert_eq!(system_port_for(Some(p), true, |q| port_taken(false, q)), Some(p));
        assert!(system_port_for(None, false, |_| false).is_some());
    }

    #[test]
    fn a_loopback_listener_counts_as_taken_with_lan_access_on() {
        let other_app = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = other_app.local_addr().unwrap().port();
        assert!(port_taken(true, p));
    }
}

#[cfg(test)]
mod sibling_tests {
    use super::sibling_files;
    use vpn_ipc::SiblingFile;

    fn file(name: &str, base64: &str) -> SiblingFile {
        SiblingFile { name: name.into(), base64: base64.into() }
    }

    #[test]
    fn picked_files_are_decoded_and_bounded() {
        let files = sibling_files(&[file("ca.crt", "eA=="), file("ta.key", "eXk=")]).unwrap();
        assert_eq!(files[0].name, "ca.crt");
        assert_eq!(files[1].bytes, b"yy");
        assert!(sibling_files(&[file("ca.crt", "not base64!")]).is_err());
        let many: Vec<_> = (0..33).map(|i| file(&format!("{i}.crt"), "")).collect();
        assert!(sibling_files(&many).is_err());
    }
}

#[cfg(test)]
mod log_level_tests {
    use super::{PROCESS_UNKNOWN_EVERY_MS, keep_repeated, log_level, process_unknown};

    #[test]
    fn an_unknown_app_is_logged_once_in_a_while() {
        assert!(process_unknown("2026/12/07 10:00:00.000000 [Error] app/router: Unable to find local process name: Access is denied."));
        assert!(!process_unknown("[Error] app/dns: failed to retrieve response"));
        let mut last = None;
        assert!(keep_repeated(&mut last, 1_000, PROCESS_UNKNOWN_EVERY_MS));
        assert!(!keep_repeated(&mut last, 2_000, PROCESS_UNKNOWN_EVERY_MS));
        assert!(!keep_repeated(&mut last, 1_000 + PROCESS_UNKNOWN_EVERY_MS - 1, PROCESS_UNKNOWN_EVERY_MS));
        assert!(keep_repeated(&mut last, 1_000 + PROCESS_UNKNOWN_EVERY_MS, PROCESS_UNKNOWN_EVERY_MS));
        assert_eq!(last, Some(1_000 + PROCESS_UNKNOWN_EVERY_MS));
    }

    #[test]
    fn one_doh_server_missing_is_not_an_error() {
        assert_eq!(log_level(r#"[Error] app/dns: failed to retrieve response for www.google.com. > Post "https://dns.quad9.net/dns-query": context deadline exceeded"#), "debug");
        assert_eq!(log_level("[Error] app/dns: failed to retrieve response for www.google.com. > context deadline exceeded"), "error");
        assert_eq!(log_level("[Error] app/dns: failed to dial namesever > common/retry: all retry attempts failed"), "debug");
        assert_eq!(log_level("[Error] app/dns: failed to read response length > io: read/write on closed pipe"), "debug");
        assert_eq!(log_level("[Error] app/dispatcher: failed to read response length"), "error");
        assert_eq!(log_level("[Warning] core: something"), "warning");
    }
}

#[cfg(test)]
mod mode_tests {
    use super::{ModeAction, local_failure, plain_error, vpn_mode_action};

    fn ovpn(id: &str) -> bool {
        id == "ovpn"
    }

    #[test]
    fn unchanged_mode_leaves_a_vpn_session_alone() {
        assert_eq!(vpn_mode_action(true, true, false, None, None, Some("ovpn"), ovpn), ModeAction::Nothing);
        assert_eq!(vpn_mode_action(true, true, false, None, None, Some("x"), ovpn), ModeAction::Nothing);
        assert_eq!(vpn_mode_action(false, false, false, None, Some("x"), None, ovpn), ModeAction::Nothing);
    }

    #[test]
    fn leaving_vpn_mode_ends_openvpn_and_reopens_xray() {
        assert_eq!(vpn_mode_action(false, true, false, None, None, Some("ovpn"), ovpn), ModeAction::EndOpenVpn);
        assert_eq!(vpn_mode_action(false, true, false, None, None, Some("x"), ovpn), ModeAction::Reopen("x".into()));
        assert_eq!(vpn_mode_action(true, false, false, None, Some("x"), None, ovpn), ModeAction::Reopen("x".into()));
    }

    #[test]
    fn a_running_connect_is_not_replaced_by_the_server_it_leaves() {
        // A VPN-mode switch keeps the old server in `vpn` until the new one is up.
        assert_eq!(vpn_mode_action(false, true, true, Some("new"), None, Some("ovpn"), ovpn), ModeAction::AfterConnect("new".into()));
        assert_eq!(vpn_mode_action(true, true, true, Some("new"), None, Some("old"), ovpn), ModeAction::Nothing);
        assert_eq!(vpn_mode_action(false, true, true, Some("ovpn"), None, Some("old"), ovpn), ModeAction::EndOpenVpn);
        assert_eq!(vpn_mode_action(true, false, true, None, None, None, ovpn), ModeAction::Nothing);
    }

    #[test]
    fn a_port_that_did_not_open_is_not_blamed_on_the_server() {
        assert!(local_failure("Xray did not open port 7754 within 8000 ms"));
        assert!(local_failure(&format!("{} has no route to 1.1.1.1 through the VPN adapter, so VPN mode would not carry traffic", vpn_core::OS)));
        assert!(local_failure("Traffic did not pass through the VPN adapter: DNS lookups through the VPN adapter failed for www.gstatic.com: No such host is known."));
        assert!(!local_failure("connect failed: no route to host"));
        let tun = "Xray stopped while starting (exit code: 0xffffffff). Xray said: [Error] proxy/tun: Interface configuration failed, retrying attempt 15/15 > unable to set DNS > Element not found.";
        assert_eq!(plain_error(tun), tun);
        assert!(local_failure(&plain_error(tun)));
        let bind =
            "Xray stopped while starting (exit code: 0xffffffff). Xray said: Failed to start: main: failed to listen TCP on 10808 > bind: Only one usage of each socket address is normally permitted.";
        assert_eq!(plain_error(bind), "A local port is already taken by another app. Pick other ports in Settings.");
        assert!(local_failure(&plain_error(bind)));
        assert!(local_failure("Xray's VPN adapter did not come up"));
        assert!(!local_failure("It didn't answer in time."));
        assert!(!local_failure("The server closed the connection during the handshake."));
    }
}

#[cfg(test)]
mod test_join_tests {
    use super::{NextTest, TestJoin, TestKind, Testing, add_next, speed_ahead, test_join};

    #[test]
    fn a_paused_speed_test_still_counts_as_running() {
        let mut speed = Testing::new(TestKind::Speed, [], 1);
        assert!(speed_ahead(&speed));
        speed.cancel.cancel();
        assert!(!speed_ahead(&speed));
        // Paused for a delay test, it carries on afterwards.
        speed.paused = true;
        assert!(speed_ahead(&speed));
        let mut real = Testing::new(TestKind::Real, [], 1);
        assert!(!speed_ahead(&real));
        real.next.push(NextTest { ids: None, kind: TestKind::Speed, concurrency: None });
        assert!(speed_ahead(&real));
    }

    #[test]
    fn a_request_never_gets_refused() {
        assert_eq!(test_join(None, &TestKind::Real), TestJoin::Start);
        assert_eq!(test_join(Some((&TestKind::Real, false)), &TestKind::Real), TestJoin::Join);
        assert_eq!(test_join(Some((&TestKind::Ping, false)), &TestKind::Real), TestJoin::After);
        assert_eq!(test_join(Some((&TestKind::Real, false)), &TestKind::Speed), TestJoin::After);
        assert_eq!(test_join(Some((&TestKind::Speed, false)), &TestKind::Real), TestJoin::Pause);
        assert_eq!(test_join(Some((&TestKind::Real, true)), &TestKind::Real), TestJoin::AfterCancelled);
        assert_eq!(test_join(Some((&TestKind::Ping, true)), &TestKind::Real), TestJoin::AfterCancelled);
    }

    #[test]
    fn requests_after_a_cancel_merge_into_one_run() {
        let real = |ids: Option<&[&str]>, concurrency| NextTest { ids: ids.map(|l| l.iter().map(|s| s.to_string()).collect()), kind: TestKind::Real, concurrency };
        let mut next = Vec::new();
        add_next(&mut next, real(Some(&["a", "b"]), None));
        add_next(&mut next, NextTest { ids: Some(vec!["x".into()]), kind: TestKind::Speed, concurrency: None });
        add_next(&mut next, real(Some(&["b", "c"]), Some(4)));
        assert_eq!(next.iter().map(|n| n.kind.clone()).collect::<Vec<_>>(), [TestKind::Real, TestKind::Speed]);
        assert_eq!(next[0].ids, Some(vec!["a".to_string(), "b".into(), "c".into()]));
        assert_eq!(next[0].concurrency, Some(4));
        add_next(&mut next, real(None, None));
        assert_eq!((next.len(), next[0].ids.clone()), (2, None));
    }
}

#[cfg(test)]
mod switch_and_reset_tests {
    use super::*;
    use vpn_core::xray::reroute::{Fact, route_changed};

    #[test]
    fn only_a_recent_pass_skips_the_check() {
        let now = 10 * FRESH_RESULT_MS;
        let r = |real: LastResult, ago: u64| Results { real: Some(real), tested_at: Some(now - ago), ..Default::default() };
        assert_eq!(fresh_ms(&r(LastResult::Ok { ms: 120 }, 1000), now, false), Some(120));
        assert_eq!(fresh_ms(&r(LastResult::Ok { ms: 120 }, FRESH_RESULT_MS + 1), now, false), None);
        assert_eq!(fresh_ms(&r(LastResult::Failed { reason: "x".into() }, 1000), now, false), None);
        // A server that only answered counts for OpenVPN, whose start proves the rest, but not for Xray.
        assert_eq!(fresh_ms(&r(LastResult::Reachable { ms: 80 }, 1000), now, true), Some(80));
        assert_eq!(fresh_ms(&r(LastResult::Reachable { ms: 80 }, 1000), now, false), None);
        assert_eq!(fresh_ms(&Results { real: Some(LastResult::Ok { ms: 1 }), ..Default::default() }, now, false), None);
    }

    #[test]
    fn the_apps_port_is_read_from_the_access_log() {
        let a = access_source("2026/12/04 10:00:00.1 from 127.0.0.1:50001 accepted tcp:example.com:443 [in-socks >> proxy]").unwrap();
        assert_eq!((a.ip().to_string(), a.port()), ("127.0.0.1".into(), 50001));
        let b = access_source("2026/12/04 10:00:00.1 from tcp:127.0.0.1:50002 accepted //example.com:443 [in-http -> proxy]").unwrap();
        assert_eq!(b.port(), 50002);
        assert_eq!(access_source("from [::1]:50003 accepted tcp:x.org:80 [in-socks >> direct]").unwrap().port(), 50003);
        let (name, ips) = parse_dns("2026/12/04 10:00:00.1 tcp:8.8.8.8:53 got answer: Example.com. -> [192.0.2.1, 2001:db8::1] 40.1ms").unwrap();
        assert_eq!((name.as_str(), ips.len()), ("example.com", 2));
        assert_eq!(parse_dns("DNS cache HIT: example.org -> []").unwrap().1.len(), 0);
        assert!(parse_dns("from 127.0.0.1:50001 accepted tcp:example.com:443 [in-socks >> proxy]").is_none());
        assert!(access_source("accepted tcp:example.com:443 [in-socks >> proxy]").is_none());
    }

    #[test]
    fn proxy_flows_reset_only_when_their_route_moves() {
        let old = vec![serde_json::json!({ "type": "field", "ip": ["127.0.0.0/8"], "outboundTag": "direct" })];
        let mut new = old.clone();
        new.push(serde_json::json!({ "type": "field", "domain": ["domain:example.com"], "outboundTag": "direct" }));
        assert!(route_changed(&old, &new, &flow_of("www.example.com", 443, "in-socks")));
        assert!(!route_changed(&old, &new, &flow_of("other.org", 443, "in-socks")));
        // SOCKS sniffs a name from a request made to an IP, the HTTP port doesn't.
        assert!(route_changed(&old, &new, &flow_of("1.2.3.4", 443, "in-socks")));
        assert!(!route_changed(&old, &new, &flow_of("1.2.3.4", 443, "in-http")));
        assert_eq!(flow_of("1.2.3.4", 443, "in-http").domain, Fact::Absent);
        // App rules aren't known for proxy flows, so they reset.
        let mut by_app = old.clone();
        by_app.push(serde_json::json!({ "type": "field", "process": ["Telegram.exe"], "outboundTag": "direct" }));
        assert!(route_changed(&old, &by_app, &flow_of("other.org", 443, "in-socks")));
    }

    #[test]
    fn a_failed_switch_goes_back_to_the_previous_server_only() {
        let a = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.10:443?security=tls&type=ws&path=%2Fws#A").unwrap();
        let b = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.11:443?security=tls&type=ws&path=%2Fws#B").unwrap();
        assert_eq!(back_to(Some(&a), &b), Some((a.id.clone(), a.name.clone())));
        assert_eq!(back_to(Some(&b), &b), None);
        assert_eq!(back_to(None, &b), None);
    }
}

#[cfg(test)]
mod cause_tests {
    use super::{CAUSES, SERVICE_GONE, cause_of, plain_error};
    use vpn_svc::proto as p;

    #[test]
    fn every_service_error_gets_its_cause() {
        let table: &[(&str, &str)] = &[
            (p::CANCELLED, "cancelled"),
            (p::OVPN_AUTH_REFUSED, "ovpn_auth_refused"),
            (p::OVPN_REFUSED_WHY, "ovpn_refused_why"),
            (p::OVPN_NEEDS_CODE, "ovpn_needs_code"),
            (p::OVPN_TURNED_AWAY, "ovpn_turned_away"),
            (p::OVPN_NO_ANSWER, "server_silent"),
            (
                "OpenVPN connected, but Windows doesn't send traffic into its tunnel. Windows has no route to 1.1.1.1 through the VPN adapter, so VPN mode would not carry traffic",
                "ovpn_routes_missing",
            ),
            ("This OpenVPN server needs a username and password", "ovpn_needs_auth"),
            ("The saved password can't be read on this PC", "ovpn_password"),
            ("This OpenVPN config can't be used: script-security isn't allowed", "ovpn_config"),
            (p::FIREWALL_BLOCKED, "firewall_blocked"),
            ("Failed to start: main: failed to start server > bind: Only one usage of each socket address is normally permitted.", "port_taken"),
            ("Xray did not open port 10808 within 8000 ms, because another app (process 77) listens on it", "port_taken"),
            ("Another VPN (WireGuard) is active. Turn it off to use VPN mode, or use App ports / Whole PC.", "other_vpn"),
            (SERVICE_GONE, "service_stopped"),
            ("The VPN-mode service closed the connection", "service_stopped"),
            ("VPN mode needs the TunRay service, which runs with administrator rights, and this copy of TunRay doesn't have it", "service_missing"),
            ("No pinned Xray core was found next to the service", "core_missing"),
            ("wintun.dll couldn't be loaded: The specified module could not be found.", "core_missing"),
            ("openvpn.exe doesn't match the pinned OpenVPN 2.6.14 build", "core_missing"),
            ("OpenVPN isn't installed with this copy of TunRay", "core_missing"),
            (&format!("{}: no answer through the tunnel", p::ADAPTER_TRAFFIC_FAILED), "adapter_traffic"),
            ("DNS lookups through the VPN adapter failed for www.gstatic.com: timed out", "tunnel_dns"),
            (&format!("{}: example.com (timed out)", p::SERVER_LOOKUP_FAILED), "lookup_failed"),
            (
                "Windows would send traffic for 1.1.1.1 past the VPN adapter, through Ethernet. Another app's routes are more specific than TunRay's, so VPN mode would not carry that traffic",
                "routes_elsewhere",
            ),
            (&format!("{}. Restart Windows, then connect again", p::ADAPTER_NEEDS_RESTART), "adapter_restart"),
            ("Xray's VPN adapter did not come up (it was listed after 900 ms)", "adapter_down"),
            ("The TunRay adapter is already up in another process, so VPN mode can't start twice", "adapter_down"),
            ("No free private subnet was found for the VPN adapter", "adapter_down"),
            ("VPN mode turned off: Xray stopped 4 times in 60 s", "core_crashed"),
            ("Xray did not open port 10808 within 8000 ms", "core_failed"),
            ("Xray stopped while starting (exit code: 23)", "core_failed"),
            ("VPN mode turned off: Xray stopped 4 times in 60 s. The last restart failed: Xray stopped while starting (exit code: 23)", "core_crashed"),
            ("VPN mode turned off: OpenVPN stopped (exit code 1)", "ovpn_stopped"),
            ("Xray rejected the config: unknown field", "core_failed"),
            ("OpenVPN stopped: Options error: Unrecognized option", "ovpn_stopped"),
            ("OpenVPN didn't finish connecting to the server within 30 seconds", "ovpn_stopped"),
            (&format!("{}: no answer on port 443 through the tunnel within 5 s", p::QUICK_CHECK_FAILED), "quick_check_failed"),
            // A quick check that failed on this PC names what failed, not only that it failed.
            (&format!("{}: {}: x", p::QUICK_CHECK_FAILED, p::ADAPTER_TRAFFIC_FAILED), "adapter_traffic"),
            (&format!("{}. Turn the kill switch off to chain through it.", p::KILL_SWITCH_CHAINED), "kill_switch_other_vpn"),
            (&format!("{} (WireGuard). Turn that VPN off, or turn the kill switch off.", p::KILL_SWITCH_OTHER_VPN), "kill_switch_other_vpn"),
            (&format!("{}: FwpmTransactionCommit0 failed (0x80320009)", p::KILL_SWITCH_FAILED), "kill_switch_failed"),
            (&super::kill_options(&super::Settings { kill_switch: true, ..Default::default() }, 1).unwrap_err(), "kill_switch_old_service"),
            (
                &super::fragment_for_start(&super::Settings { fragment: true, ..Default::default() }, &vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?sni=a.example#t").unwrap(), 2)
                    .unwrap_err(),
                "fragment_old_service",
            ),
            (&format!("{}. Reinstall TunRay to update it.", super::FINALMASK_OLD_SERVICE), "finalmask_old_service"),
            (vpn_core::certpin::INSECURE_REASON, "insecure_link"),
            (vpn_core::certpin::INSECURE_REASON_NO_PIN, "insecure_link"),
            (&format!("{} for www.gstatic.com: no answer within 6000 ms", p::SERVER_DNS_FAILED), "server_dns"),
            (&format!("{}: {} for www.gstatic.com: no answer within 6000 ms", p::QUICK_CHECK_FAILED, p::SERVER_DNS_FAILED), "server_dns"),
            (&super::plain_error(&format!("{} for x: the local SOCKS port refused the connection", p::SERVER_DNS_FAILED)), "server_dns"),
            (&format!("{} (no answer within 6000 ms)", vpn_core::tester::LOOKUPS_FAILED), "server_dns"),
            (&format!("{}: no answer from 1.1.1.1:53 through the tunnel", p::OVPN_NO_TRAFFIC), "ovpn_no_traffic"),
            // After going live, the quick check's marker comes first, and the tunnel that passed nothing still wins.
            (&format!("{}: {}: no answer on port 443 through the tunnel within 3 s", p::QUICK_CHECK_FAILED, p::OVPN_NO_TRAFFIC), "ovpn_no_traffic"),
        ];
        for (error, want) in table {
            assert_eq!(cause_of(&error.replace("Windows", vpn_core::OS)), Some(*want), "{error}");
        }
    }

    #[test]
    fn plain_errors_keep_their_cause() {
        assert_eq!(cause_of(&plain_error("listen tcp 127.0.0.1:10808: bind: address already in use")), Some("port_taken"));
        // Server-side reasons are left to the network check.
        for raw in ["read: connection reset by peer", "i/o timeout", "connection refused", "no such host", "HTTP 503"] {
            assert_eq!(cause_of(&plain_error(raw)), None, "{raw}");
        }
    }

    #[test]
    fn an_openvpn_tunnel_that_passes_nothing_is_said_plainly() {
        let raw = format!("{}: {}: tls handshake eof", p::QUICK_CHECK_FAILED, p::OVPN_NO_TRAFFIC);
        let shown = plain_error(&raw);
        // Not "the server closed the connection during the handshake": that handshake went to a test address.
        assert_eq!(shown, format!("{}.", p::OVPN_NO_TRAFFIC));
        assert_eq!(cause_of(&shown), Some("ovpn_no_traffic"));
        // The server is to blame, so the network check runs and the result is kept.
        assert!(!super::local_failure(&raw));
    }

    #[test]
    fn only_failures_on_this_pc_name_the_other_vpn() {
        let blamed = [
            "Xray's VPN adapter did not come up: Windows didn't list it within 8 s",
            "Xray did not open port 54041 within 8000 ms. Xray said: Failed to find matching adapter name: Element not found. (Code 0x00000490) | Using existing driver 0.14 | Creating adapter",
            "Traffic did not pass through the VPN adapter: no answer through the tunnel",
            "DNS lookups through the VPN adapter failed for www.gstatic.com: timed out",
            "Windows would send traffic for 1.1.1.1 past the VPN adapter, through Ethernet. Another app's routes are more specific than TunRay's, so VPN mode would not carry that traffic",
            "OpenVPN connected, but Windows doesn't send traffic into its tunnel. Windows has no route to 1.1.1.1 through the VPN adapter, so VPN mode would not carry traffic",
            "OpenVPN signed in, but no traffic passed through its tunnel: no answer from 1.1.1.1:53 through the tunnel",
        ];
        for e in blamed {
            assert!(super::other_vpn_may_block(&e.replace("Windows", vpn_core::OS)), "{e}");
        }
        let not_blamed = [
            "Xray did not open port 10808 within 8000 ms, because another app (process 77) listens on it",
            "Xray rejected the config: unknown field",
            p::OVPN_AUTH_REFUSED,
            p::OVPN_NO_ANSWER,
            p::FIREWALL_BLOCKED,
            "Name lookups through the server failed for www.gstatic.com: no answer within 6000 ms",
            "read: connection reset by peer",
        ];
        for e in not_blamed {
            assert!(!super::other_vpn_may_block(e), "{e}");
        }
    }

    #[test]
    fn codes_are_unique() {
        let mut codes: Vec<&str> = CAUSES.iter().map(|(c, _)| *c).collect();
        codes.sort_unstable();
        let n = codes.len();
        codes.dedup();
        assert_eq!(codes.len(), n);
    }
}

#[cfg(test)]
mod link_tests {
    use super::{LINK_GRACE, LinkCheck, LinkLost, SERVICE_GONE, link_lost_transition};
    use std::time::Duration;
    use vpn_svc::proto::{Phase, Status};

    #[test]
    fn a_service_that_still_runs_keeps_vpn_mode_on() {
        let running = Status { running: true, phase: Phase::Running, ..Default::default() };
        assert_eq!(link_lost_transition(Duration::from_secs(2), &LinkCheck::Status(running.clone())), LinkLost::Kept);
        assert_eq!(link_lost_transition(Duration::from_secs(28), &LinkCheck::Status(running)), LinkLost::Kept);
    }

    #[test]
    fn an_idle_service_turns_vpn_mode_off_with_its_reason() {
        let idle = Status { error: Some("VPN mode turned off: Xray stopped 4 times in 60 s".into()), ..Default::default() };
        match link_lost_transition(Duration::from_secs(2), &LinkCheck::Status(idle)) {
            LinkLost::Gone(s) => assert_eq!(s.error.as_deref(), Some("VPN mode turned off: Xray stopped 4 times in 60 s")),
            other => panic!("{other:?}"),
        }
        // A service that restarted answers idle without an error. Its session is gone all the same.
        match link_lost_transition(Duration::from_secs(2), &LinkCheck::Status(Status::default())) {
            LinkLost::Gone(s) => assert_eq!(s.error.as_deref(), Some(SERVICE_GONE)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn no_service_waits_out_the_grace_period_unless_it_stopped() {
        assert_eq!(link_lost_transition(Duration::from_secs(2), &LinkCheck::NoService { stopped: false }), LinkLost::Waiting);
        assert_eq!(link_lost_transition(LINK_GRACE - Duration::from_millis(1), &LinkCheck::NoService { stopped: false }), LinkLost::Waiting);
        assert!(matches!(link_lost_transition(LINK_GRACE, &LinkCheck::NoService { stopped: false }), LinkLost::Gone(_)));
        assert!(matches!(link_lost_transition(Duration::from_secs(2), &LinkCheck::NoService { stopped: true }), LinkLost::Gone(_)));
        // A service busy starting or stopping gets the same limit.
        let busy = LinkCheck::Status(Status { phase: Phase::Stopping, ..Default::default() });
        assert_eq!(link_lost_transition(Duration::from_secs(10), &busy), LinkLost::Waiting);
        assert!(matches!(link_lost_transition(Duration::from_secs(31), &busy), LinkLost::Gone(_)));
    }
}

#[cfg(test)]
mod kill_switch_tests {
    use super::{
        FRAGMENT_OLD_SERVICE, KILL_SWITCH_OLD_SERVICE, MASQUE_OLD_SERVICE, PROXY_OLD_SERVICE, Settings, blocked_retry_wait, fragment_for_start, kill_options, local_failure, proxy_server_check,
        shaping, with_known_reason,
    };
    use vpn_svc::proto::{KILL_SWITCH_VERSION, KillOptions};

    #[test]
    fn the_kill_switch_is_off_until_turned_on_and_lets_the_lan_through_by_default() {
        let s = Settings::default();
        assert!(!s.kill_switch);
        assert!(s.kill_switch_lan);
        // A settings file from before the kill switch gets the same.
        let old: Settings = serde_json::from_str(r#"{"vpn_mode":true,"vpn_dns":"1.1.1.1"}"#).unwrap();
        assert!(!old.kill_switch && old.kill_switch_lan);
        let v = serde_json::to_value(Settings { kill_switch: true, kill_switch_lan: false, ..Default::default() }).unwrap();
        assert_eq!((v["kill_switch"].as_bool(), v["kill_switch_lan"].as_bool()), (Some(true), Some(false)));
        let back: Settings = serde_json::from_value(v).unwrap();
        assert!(back.kill_switch && !back.kill_switch_lan);
    }

    #[test]
    fn a_start_carries_the_kill_switch_only_when_on_and_the_service_knows_it() {
        let off = Settings::default();
        let on = Settings { kill_switch: true, ..Default::default() };
        let no_lan = Settings { kill_switch: true, kill_switch_lan: false, ..Default::default() };
        // Off: nothing is sent, so even a service from before the kill switch takes the Start.
        assert_eq!(kill_options(&off, 1), Ok(None));
        assert_eq!(kill_options(&off, KILL_SWITCH_VERSION), Ok(None));
        assert_eq!(kill_options(&on, KILL_SWITCH_VERSION), Ok(Some(KillOptions { allow_lan: true })));
        assert_eq!(kill_options(&no_lan, KILL_SWITCH_VERSION + 1), Ok(Some(KillOptions { allow_lan: false })));
        // An older service would refuse the field, and VPN mode must not start without the block the user asked for.
        let e = kill_options(&on, KILL_SWITCH_VERSION - 1).unwrap_err();
        assert!(e.starts_with(KILL_SWITCH_OLD_SERVICE), "{e}");
        assert!(local_failure(&e));
    }

    #[test]
    fn censorship_settings_start_off_and_old_files_keep_todays_behaviour() {
        let old: Settings = serde_json::from_str(r#"{"vpn_mode":true,"vpn_dns":"1.1.1.1"}"#).unwrap();
        assert!(!old.fragment);
        assert_eq!(old.fragment_settings, vpn_core::antifilter::Fragment::default());
        assert_eq!(old.default_fingerprint, "");
        assert_eq!(shaping(&old), vpn_core::antifilter::Shaping::default());
        let on = Settings { fragment: true, default_fingerprint: "chrome".into(), ..Default::default() };
        let s = shaping(&on);
        assert_eq!(s.fragment, Some(vpn_core::antifilter::Fragment::default()));
        assert_eq!(s.fingerprint, "chrome");
    }

    #[test]
    fn a_start_carries_the_split_only_when_on_and_the_service_knows_it() {
        let on = Settings { fragment: true, ..Default::default() };
        let tls = vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?sni=a.example#t").unwrap();
        assert_eq!(fragment_for_start(&Settings::default(), &tls, 1), Ok(None));
        assert_eq!(fragment_for_start(&on, &tls, vpn_svc::proto::FRAGMENT_VERSION), Ok(Some(vpn_core::antifilter::Fragment::default())));
        // Hysteria2 has no TCP hello to split, so an older service still starts it.
        let hy = vpn_core::parse::parse_link("hy2://pw@203.0.113.1:443?sni=a.example#h").unwrap();
        assert_eq!(fragment_for_start(&on, &hy, 1), Ok(None));
        let e = fragment_for_start(&on, &tls, vpn_svc::proto::FRAGMENT_VERSION - 1).unwrap_err();
        assert!(e.starts_with(FRAGMENT_OLD_SERVICE) && local_failure(&e), "{e}");
    }

    #[test]
    fn an_older_service_is_not_sent_a_socks_or_http_server() {
        let socks = vpn_core::parse::parse_link("socks://dXNlcjpwYXNz@203.0.113.1:1080#s").unwrap();
        let vless = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.1:443?security=tls#v").unwrap();
        assert_eq!(proxy_server_check(&socks, vpn_svc::proto::PROXY_SERVER_VERSION), Ok(()));
        assert_eq!(proxy_server_check(&vless, 1), Ok(()));
        let e = proxy_server_check(&socks, vpn_svc::proto::PROXY_SERVER_VERSION - 1).unwrap_err();
        assert!(e.starts_with(PROXY_OLD_SERVICE) && local_failure(&e), "{e}");
        assert_eq!(super::cause_of(&e), Some("proxy_old_service"));
    }

    #[test]
    fn an_older_service_is_not_sent_a_warp_server_or_an_entry_server() {
        let keys = vpn_core::warp::Keys { private_key: "a2V5".into(), public_key: "cHVi".into(), address: vec!["172.16.0.2/32".into()], ..Default::default() };
        let warp = vpn_core::warp::profile(&keys, "WARP", &vpn_core::warp::Options { http2: true, sni: "chatgpt.com".into(), ..Default::default() });
        let vless = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.1:443?security=tls#v").unwrap();
        let behind = vpn_core::chain::attach(&vless, &warp);
        for p in [&warp, &behind] {
            assert_eq!(proxy_server_check(p, vpn_svc::proto::MASQUE_VERSION), Ok(()));
            let e = proxy_server_check(p, vpn_svc::proto::MASQUE_VERSION - 1).unwrap_err();
            assert!(e.starts_with(MASQUE_OLD_SERVICE) && local_failure(&e), "{e}");
            assert_eq!(super::cause_of(&e), Some("masque_old_service"));
        }
        assert_eq!(proxy_server_check(&vless, 1), Ok(()));
        // A SOCKS entry needs what a SOCKS server needs.
        let socks = vpn_core::parse::parse_link("socks://dXNlcjpwYXNz@203.0.113.1:1080#s").unwrap();
        assert!(proxy_server_check(&vpn_core::chain::attach(&vless, &socks), vpn_svc::proto::PROXY_SERVER_VERSION - 1).unwrap_err().starts_with(PROXY_OLD_SERVICE));
    }

    #[test]
    fn an_insecure_link_names_the_likely_cause_once() {
        let p = vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?sni=a.example&allowInsecure=1#t").unwrap();
        let why = with_known_reason(&p, "It didn't answer in time.".into());
        assert_eq!(why, format!("It didn't answer in time. {}", vpn_core::certpin::INSECURE_REASON));
        assert_eq!(with_known_reason(&p, why.clone()), why);
        let hy = vpn_core::parse::parse_link("hy2://pw@203.0.113.1:443?sni=a.example&insecure=1#h").unwrap();
        assert!(with_known_reason(&hy, "x".into()).ends_with(vpn_core::certpin::INSECURE_REASON_NO_PIN));
        let safe = vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?sni=a.example#t").unwrap();
        assert_eq!(with_known_reason(&safe, "x".into()), "x");
    }

    #[test]
    fn a_server_on_ipv6_without_ipv6_says_so() {
        assert!(!vpn_core::netenv::lacks_ipv6("203.0.113.1") && !vpn_core::netenv::lacks_ipv6("a.example"));
        assert!(!vpn_core::netenv::lacks_ipv6("::1"));
        let e = format!("It didn't answer in time. {}", vpn_core::netenv::NO_IPV6);
        assert_eq!(super::cause_of(&e), Some("no_ipv6"));
    }

    #[test]
    fn kill_switch_refusals_are_problems_on_this_pc() {
        use vpn_svc::proto as p;
        for e in [p::KILL_SWITCH_CHAINED, p::KILL_SWITCH_OTHER_VPN, p::KILL_SWITCH_FAILED] {
            assert!(local_failure(&format!("{e}. More text")), "{e}");
        }
    }

    fn daemon(tag: &str) -> (std::path::PathBuf, std::sync::Arc<super::Daemon>) {
        let d = std::env::temp_dir().join(format!("tunray-kill-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        (d, daemon)
    }

    #[tokio::test]
    async fn opening_picks_vpn_mode_unless_told_to_keep_the_last_mode() {
        let (d, first) = daemon("open-mode");
        drop(first);
        let open = || super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        assert!(open().inner.lock().await.settings.open_in_vpn, "a new install forgot it at its second start");
        // Someone who used it before but never changed a setting.
        std::fs::remove_file(d.join(super::SETTINGS)).unwrap();
        assert!(!open().inner.lock().await.settings.open_in_vpn);
        // The saved mode, whether the service is there, and the mode after opening.
        for (n, (saved, service, vpn)) in [
            // Saved by a version before the setting: an update keeps the mode.
            (r#"{"vpn_mode":false}"#, true, false),
            (r#"{"vpn_mode":false,"open_in_vpn":true}"#, true, true),
            (r#"{"vpn_mode":false,"open_in_vpn":true}"#, false, false),
            (r#"{"vpn_mode":true}"#, false, true),
            (r#"{"vpn_mode":false,"open_in_vpn":false}"#, true, false),
            (r#"{"vpn_mode":true,"open_in_vpn":false}"#, true, true),
        ]
        .into_iter()
        .enumerate()
        {
            // A folder each, since the one before may still be saving.
            let d = d.join(n.to_string());
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(super::SETTINGS), saved).unwrap();
            let daemon = super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
            daemon.service_found(service).await;
            assert_eq!(daemon.inner.lock().await.settings.vpn_mode, vpn, "{saved} with service {service}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    // Nothing here reaches the service: these only set the engine's own flags.
    #[tokio::test]
    async fn failed_tests_are_not_saved_while_blocked() {
        use std::sync::atomic::Ordering::SeqCst;
        use vpn_core::tester::{Outcome, TestResult};
        let (d, daemon) = daemon("tests");
        let result = |id: &str, outcome| TestResult { id: id.into(), outcome, via_vpn: false, country: None };
        daemon.blocked.store(true, SeqCst);
        daemon.record_test(result("a", Outcome::Failed { reason: "timed out".into() }), &super::TestKind::Real, false).await;
        daemon.record_test(result("b", Outcome::Ok { ms: 120 }), &super::TestKind::Real, false).await;
        assert_eq!(daemon.unsaved_failures.load(SeqCst), 1);
        {
            let inner = daemon.inner.lock().await;
            assert!(!inner.results.contains_key("a"), "a failure under the block was saved");
            assert!(matches!(inner.results.get("b").and_then(|r| r.real.clone()), Some(super::LastResult::Ok { ms: 120 })));
        }
        // Once the block is gone, failures count again.
        daemon.blocked.store(false, SeqCst);
        daemon.record_test(result("a", Outcome::Failed { reason: "timed out".into() }), &super::TestKind::Real, false).await;
        assert!(matches!(daemon.inner.lock().await.results.get("a").and_then(|r| r.real.clone()), Some(super::LastResult::Failed { .. })));
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    // The kill switch keeps decoys in while VPN mode is on, without blocking anything else.
    #[cfg(windows)]
    #[tokio::test]
    async fn servers_that_need_a_decoy_are_not_blamed_on_a_block() {
        use std::sync::atomic::Ordering::SeqCst;
        use vpn_core::tester::{Outcome, TestResult};
        let (d, daemon) = daemon("no-decoy");
        {
            let mut inner = daemon.inner.lock().await;
            inner.settings.kill_switch = true;
            inner.vpn = Some((vpn_core::parse::parse_link("trojan://pw@192.0.2.1:443#live").unwrap(), 1));
            inner.results.entry("a".into()).or_default().split = Some(vpn_core::antifilter::Step::Decoy);
        }
        let failed = |id: &str| TestResult { id: id.into(), outcome: Outcome::Failed { reason: "timed out".into() }, via_vpn: false, country: None };
        daemon.record_test(failed("a"), &super::TestKind::Real, false).await;
        daemon.record_test(failed("b"), &super::TestKind::Real, false).await;
        assert_eq!((daemon.unsaved_failures.load(SeqCst), daemon.unsaved_decoys.load(SeqCst)), (1, 1));
        daemon.blocked.store(true, SeqCst);
        daemon.record_test(failed("a"), &super::TestKind::Real, false).await;
        assert_eq!((daemon.unsaved_failures.load(SeqCst), daemon.unsaved_decoys.load(SeqCst)), (2, 1));
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    // A server gets its second try after the first one failed, which can end long after the network is back.
    #[tokio::test]
    async fn a_first_try_without_a_network_stays_unsaved() {
        use std::sync::atomic::Ordering::SeqCst;
        use vpn_core::tester::{Outcome, TestResult};
        let (d, daemon) = daemon("late-tries");
        let failed = || TestResult { id: "a".into(), outcome: Outcome::Failed { reason: "timed out".into() }, via_vpn: false, country: None };
        for (unplugged, saved) in [(true, false), (false, true)] {
            daemon.inner.lock().await.testing = Some(super::Testing::new(super::TestKind::Real, ["a".to_string()], 1));
            daemon.unplugged.store(unplugged, SeqCst);
            daemon.doubt([&"a".to_string()], 6).await;
            daemon.unplugged.store(false, SeqCst);
            daemon.offline_at.store(0, SeqCst);
            *daemon.line.lock().unwrap() = (0, false);
            daemon.record_test(failed(), &super::TestKind::Real, false).await;
            assert_eq!(daemon.inner.lock().await.results.contains_key("a"), saved, "unplugged: {unplugged}");
        }
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn a_direct_test_is_off_at_start_and_needs_the_kill_switch() {
        let (d, daemon) = daemon("direct");
        assert!(daemon.snapshot().await.conn.direct_test.is_none());
        let e = daemon.direct_test(Some("a".into()), None).await.unwrap_err().to_string();
        assert!(e.contains("kill switch"), "{e}");
        // Turning it off when it isn't on does nothing.
        assert!(daemon.direct_test(None, None).await.unwrap().is_empty());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn a_direct_test_refuses_the_server_in_use_and_never_shows_past_its_end() {
        let (d, daemon) = daemon("direct-live");
        let server =
            |id: &str, name: &str| super::Profile { id: id.into(), ..vpn_core::parse::import_text(&format!("trojan://pw@203.0.113.7:443?security=tls&sni=x.example#{name}")).profiles.remove(0) };
        let (live, twin) = (server("live", "one"), server("twin", "two"));
        {
            let mut inner = daemon.inner.lock().await;
            inner.settings.kill_switch = true;
            inner.settings.vpn_mode = true;
            inner.phase = super::ConnPhase::On;
            inner.profiles = vec![live.clone(), twin];
            inner.vpn = Some((live, 1));
        }
        for id in ["live", "twin"] {
            let e = daemon.direct_test(Some(id.into()), None).await.unwrap_err().to_string();
            assert!(e.contains("connected through that server"), "{e}");
        }
        assert!(daemon.direct_test(Some("gone".into()), None).await.unwrap_err().to_string().contains("no longer"));
        let set = |until| *daemon.direct.lock().unwrap() = Some(super::DirectTestView { id: "twin".into(), until });
        set(super::now_ms() + 60_000);
        assert!(daemon.snapshot().await.conn.direct_test.is_some());
        set(super::now_ms() - 1);
        assert!(daemon.snapshot().await.conn.direct_test.is_none());
        // TunRay moved to the server under test.
        set(super::now_ms() + 60_000);
        daemon.inner.lock().await.vpn.as_mut().unwrap().0.id = "twin".into();
        daemon.broadcast_state().await;
        assert!(daemon.direct.lock().unwrap().is_none());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn the_background_retry_needs_a_session_that_ran_under_the_block() {
        use std::sync::atomic::Ordering::SeqCst;
        let (d, daemon) = daemon("retry");
        {
            let mut inner = daemon.inner.lock().await;
            inner.settings.vpn_mode = true;
            inner.settings.kill_switch = true;
        }
        daemon.blocked.store(true, SeqCst);
        let retry = super::VpnRetry::default();
        // A first connect that failed under the block isn't retried.
        assert!(daemon.may_retry(&retry).await.is_none());
        daemon.live_under_block.store(true, SeqCst);
        assert!(daemon.may_retry(&retry).await.is_some());
        // Not while another connect runs, and not once the kill switch or VPN mode is off.
        daemon.inner.lock().await.phase = super::ConnPhase::Connecting;
        assert!(daemon.may_retry(&retry).await.is_none());
        daemon.inner.lock().await.phase = super::ConnPhase::Off;
        daemon.inner.lock().await.settings.kill_switch = false;
        assert!(daemon.may_retry(&retry).await.is_none());
        daemon.inner.lock().await.settings.kill_switch = true;
        daemon.inner.lock().await.settings.vpn_mode = false;
        assert!(daemon.may_retry(&retry).await.is_none());
        daemon.inner.lock().await.settings.vpn_mode = true;
        daemon.blocked.store(false, SeqCst);
        assert!(daemon.may_retry(&retry).await.is_none());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn retries_while_blocked_slow_down_and_level_off() {
        let waits: Vec<u64> = (0..8).map(|r| blocked_retry_wait(r).as_secs()).collect();
        assert!(waits.windows(2).all(|w| w[0] <= w[1]), "{waits:?}");
        assert_eq!(waits[0], 3);
        assert_eq!(*waits.last().unwrap(), 60);
        assert_eq!(blocked_retry_wait(u32::MAX).as_secs(), 60);
    }
}

#[cfg(test)]
mod speed_tests {
    fn daemon(tag: &str) -> (std::path::PathBuf, std::sync::Arc<super::Daemon>) {
        let d = std::env::temp_dir().join(format!("tunray-speed-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        (d, daemon)
    }

    #[tokio::test]
    async fn an_openvpn_server_that_is_not_live_is_reported_unsupported() {
        let (d, daemon) = daemon("ovpn");
        let p = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", None).unwrap().profile;
        daemon.inner.lock().await.profiles.push(p.clone());
        let mut events = daemon.events.subscribe();
        let (ok, err) = daemon.speed_batch(std::slice::from_ref(&p), None, &tokio_util::sync::CancellationToken::new()).await;
        assert_eq!(ok, 0);
        assert!(err.is_none());
        match daemon.inner.lock().await.results.get(&p.id).and_then(|r| r.speed.clone()) {
            Some(super::SpeedResult::Unsupported { reason }) => assert_eq!(reason, super::OPENVPN_SPEED),
            r => panic!("{r:?}"),
        }
        assert!(matches!(events.try_recv(), Ok(super::Event::SpeedResult { result: super::SpeedResult::Unsupported { .. }, .. })));
        // Saved while the run goes on, not only when it ends, and loaded again after a restart.
        let saved = || std::fs::read_to_string(d.join(super::RESULTS)).unwrap_or_default();
        for _ in 0..100 {
            if saved().contains("speed_at") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(saved().contains("speed_at"), "{}", saved());
        drop(daemon);
        let again = super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        let kept = again.inner.lock().await.results.get(&p.id).cloned().unwrap_or_default();
        assert!(matches!(kept.speed, Some(super::SpeedResult::Unsupported { .. })) && kept.speed_at.is_some(), "{kept:?}");
        drop(again);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn speed_settings_are_checked_and_kept_in_range() {
        let (d, daemon) = daemon("settings");
        let mut v = daemon.settings().await;
        assert_eq!(v["speed_url"], vpn_core::tester::DEFAULT_SPEED_URL);
        assert_eq!((v["speed_mb"].as_u64(), v["speed_secs"].as_u64()), (Some(10), Some(10)));
        v["speed_url"] = "not an address".into();
        assert!(daemon.set_settings(v.clone()).await.is_err());
        v["speed_url"] = " https://example.com/file.bin ".into();
        v["speed_mb"] = 500.into();
        v["speed_secs"] = 1.into();
        let saved = daemon.set_settings(v).await.unwrap();
        assert_eq!(saved["speed_url"], "https://example.com/file.bin");
        assert_eq!((saved["speed_mb"].as_u64(), saved["speed_secs"].as_u64()), (Some(100), Some(3)));
        let mut v = saved;
        v["speed_mb"] = 1.into();
        assert_eq!(daemon.set_settings(v).await.unwrap()["speed_mb"].as_u64(), Some(1));
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn censorship_settings_are_checked_and_never_touch_saved_servers() {
        let (d, daemon) = daemon("censor");
        let p = vpn_core::parse::parse_link("trojan://pw@203.0.113.1:443?sni=a.example&allowInsecure=1#t").unwrap();
        daemon.inner.lock().await.profiles.push(p.clone());
        let mut v = daemon.settings().await;
        assert_eq!((v["fragment"].as_bool(), v["default_fingerprint"].as_str()), (Some(false), Some("")));
        v["default_fingerprint"] = "curl".into();
        assert!(daemon.set_settings(v.clone()).await.is_err());
        v["default_fingerprint"] = "chrome".into();
        v["fragment"] = true.into();
        v["fragment_settings"] = serde_json::json!({ "packets": "tlshello", "length": [0, 10], "delay": [0, 0] });
        assert!(daemon.set_settings(v.clone()).await.is_err());
        v["fragment_settings"] = serde_json::json!({ "packets": "1-3", "length": [1, 5], "delay": [0, 2] });
        let saved = daemon.set_settings(v).await.unwrap();
        assert_eq!(saved["fragment_settings"]["packets"], "1-3");
        let kept = daemon.inner.lock().await.profiles[0].clone();
        assert_eq!(kept, p, "a setting changed a saved server");
        // Trusting the certificate saves the pin and keeps the id.
        daemon.inner.lock().await.results.insert(p.id.clone(), super::Results { real: Some(super::LastResult::Failed { reason: "x".into() }), ..Default::default() });
        assert!(daemon.pin_certificate(p.id.clone(), "zz".into()).await.is_err());
        daemon.pin_certificate(p.id.clone(), "AB:".repeat(31) + "AB").await.unwrap();
        let inner = daemon.inner.lock().await;
        assert_eq!(inner.profiles[0].id, p.id);
        assert_eq!(inner.profiles[0].extra.get("pcs"), Some(&"ab".repeat(32)));
        assert!(inner.results.get(&p.id).is_some_and(|r| r.real.is_none()));
        assert!(!vpn_core::certpin::can_pin(&inner.profiles[0]));
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn servers_wait_while_the_connection_speed_runs() {
        let (d, daemon) = daemon("busy");
        let p = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", None).unwrap().profile;
        daemon.inner.lock().await.profiles.push(p.clone());
        daemon.speed_current.store(true, std::sync::atomic::Ordering::SeqCst);
        let e = daemon.test(Some(vec![p.id.clone()]), super::TestKind::Speed, None).await.unwrap_err();
        assert!(format!("{e}").contains("already running"), "{e}");
        assert!(daemon.inner.lock().await.testing.is_none());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn the_connection_speed_needs_a_connection() {
        let (d, daemon) = daemon("current");
        let e = daemon.speed_test_current().await.unwrap_err();
        assert!(format!("{e}").contains("Connect first"), "{e}");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod share_tests {
    fn daemon(tag: &str) -> (std::path::PathBuf, std::sync::Arc<super::Daemon>) {
        let d = std::env::temp_dir().join(format!("tunray-share-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = super::Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        (d, daemon)
    }

    fn server(link: &str, group: &str) -> super::Profile {
        let mut p = vpn_core::parse::parse_link(link).unwrap();
        p.group = group.into();
        p
    }

    #[tokio::test]
    async fn links_come_in_list_order_and_openvpn_is_skipped() {
        let (d, daemon) = daemon("export");
        let a = server("trojan://pw@203.0.113.1:443?sni=a.example#A", "g");
        let b = server("trojan://pw@203.0.113.2:443?sni=b.example#B", "g");
        let o = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", Some("Office")).unwrap().profile;
        daemon.inner.lock().await.profiles.extend([a.clone(), o.clone(), b.clone()]);
        let out = daemon.export_links(vec![b.id.clone(), o.id.clone(), a.id.clone(), "gone".into()]).await;
        assert_eq!(out.links.len(), 2);
        assert!(out.links[0].ends_with("#A") && out.links[1].ends_with("#B"), "{:?}", out.links);
        assert_eq!(out.names, ["A", "B"]);
        assert_eq!(out.skipped, vec!["Office".to_string()]);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn removal_after_a_test_keeps_servers_that_failed_only_vpn_lookups() {
        let (d, daemon) = daemon("remove-failed");
        let a = server("trojan://pw@203.0.113.1:443?sni=a.example#A", "Provider");
        let b = server("trojan://pw@203.0.113.2:443?sni=b.example#B", "Provider");
        {
            let mut inner = daemon.inner.lock().await;
            inner.profiles.extend([a.clone(), b.clone()]);
            let failed = |reason: String| super::Results { real: Some(super::LastResult::Failed { reason }), ..Default::default() };
            inner.results.insert(a.id.clone(), failed("The server didn't answer in time".into()));
            inner.results.insert(b.id.clone(), failed(super::server_dns_reason()));
        }
        assert_eq!(daemon.remove_failed_where(Some(&[a.id.clone(), b.id.clone()].into())).await.unwrap(), 1);
        assert_eq!(daemon.inner.lock().await.profiles.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), [b.id.as_str()]);
        // Asked for by the user, every failed server goes.
        assert_eq!(daemon.remove_failed().await.unwrap(), 1);
        assert!(daemon.inner.lock().await.profiles.is_empty());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn removal_after_a_test_leaves_failures_from_earlier_tests() {
        use super::{LastResult, TestKind, Testing, tester};
        let (d, daemon) = daemon("remove-tested");
        let list: Vec<_> = (1..=4).map(|n| server(&format!("trojan://pw@203.0.113.{n}:443?sni=a.example#{n}"), "Provider")).collect();
        let ids: Vec<String> = list.iter().map(|p| p.id.clone()).collect();
        let late = || "The server didn't answer in time".to_string();
        {
            let mut inner = daemon.inner.lock().await;
            inner.profiles.extend(list);
            for id in &ids {
                inner.results.insert(id.clone(), super::Results { real: Some(LastResult::Failed { reason: late() }), ..Default::default() });
            }
            // The last one is in the run too, but its failure isn't saved, as when the kill switch blocks the test.
            inner.testing = Some(Testing::new(TestKind::Real, ids[1..].iter().cloned(), 1));
        }
        let result = |id: &str, outcome| tester::TestResult { id: id.into(), outcome, via_vpn: false, country: None };
        daemon.record_test(result(&ids[1], tester::Outcome::Ok { ms: 80 }), &TestKind::Real, false).await;
        daemon.record_test(result(&ids[2], tester::Outcome::Failed { reason: late() }), &TestKind::Real, false).await;
        let failed = daemon.inner.lock().await.testing.take().unwrap().failed;
        assert_eq!(daemon.remove_failed_where(Some(&failed)).await.unwrap(), 1);
        assert_eq!(daemon.inner.lock().await.profiles.iter().map(|p| p.id.clone()).collect::<Vec<_>>(), [ids[0].clone(), ids[1].clone(), ids[3].clone()]);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn an_edited_link_keeps_name_group_and_place_and_moves_references() {
        let (d, daemon) = daemon("replace");
        let a = server("trojan://pw@203.0.113.1:443?sni=a.example#A", "Provider");
        let b = server("trojan://pw@203.0.113.2:443?sni=b.example#B", "Provider");
        {
            let mut inner = daemon.inner.lock().await;
            inner.profiles.extend([a.clone(), b.clone()]);
            inner.results.insert(a.id.clone(), super::Results { real: Some(super::LastResult::Ok { ms: 90 }), ..Default::default() });
            inner.settings.last_server = Some(a.id.clone());
        }
        let new_id = daemon.replace_server(a.id.clone(), "trojan://pw@203.0.113.9:8443?sni=a.example#Name in link".into()).await.unwrap();
        assert_ne!(new_id, a.id);
        {
            let inner = daemon.inner.lock().await;
            let p = &inner.profiles[0];
            assert_eq!((p.id.as_str(), p.name.as_str(), p.group.as_str(), p.address.as_str(), p.port), (new_id.as_str(), "A", "Provider", "203.0.113.9", 8443));
            assert!(!inner.results.contains_key(&a.id) && !inner.results.contains_key(&new_id), "results from the old details stay behind");
            assert_eq!(inner.settings.last_server.as_deref(), Some(new_id.as_str()));
        }
        // Saved to disk too.
        let saved: Vec<super::Profile> = serde_json::from_slice(&std::fs::read(d.join(super::PROFILES)).unwrap()).unwrap();
        assert!(saved.iter().any(|p| p.id == new_id));
        // The same details again change nothing.
        assert_eq!(daemon.replace_server(new_id.clone(), "trojan://pw@203.0.113.9:8443?sni=a.example#x".into()).await.unwrap(), new_id);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn edits_that_collide_or_cannot_apply_are_refused() {
        let (d, daemon) = daemon("refuse");
        let a = server("trojan://pw@203.0.113.1:443?sni=a.example#A", "g");
        let b = server("trojan://pw@203.0.113.2:443?sni=b.example#B", "g");
        let o = vpn_core::parse::ovpn::parse_ovpn("client\nremote vpn.example.net 1194\n", Some("Office")).unwrap().profile;
        daemon.inner.lock().await.profiles.extend([a.clone(), b.clone(), o.clone()]);
        let err = |r: anyhow::Result<String>| r.unwrap_err().to_string();
        assert_eq!(err(daemon.replace_server(a.id.clone(), "trojan://pw@203.0.113.2:443?sni=b.example#B".into()).await), "That link is already in your list as another server");
        assert_eq!(err(daemon.replace_server(a.id.clone(), "not a link".into()).await), "That link can't be read. The Logs page says why.");
        assert_eq!(err(daemon.replace_server(a.id.clone(), "trojan://pw@203.0.113.3:443\ntrojan://pw@203.0.113.4:443".into()).await), "Paste one link only");
        assert_eq!(err(daemon.replace_server(o.id.clone(), "trojan://pw@203.0.113.3:443".into()).await), "OpenVPN servers have no link to edit");
        assert_eq!(err(daemon.replace_server("gone".into(), "trojan://pw@203.0.113.3:443".into()).await), "That server no longer exists");
        daemon.inner.lock().await.queued = Some(a.id.clone());
        assert_eq!(err(daemon.replace_server(a.id.clone(), "trojan://pw@203.0.113.3:443".into()).await), "Disconnect from this server before you change its link");
        daemon.inner.lock().await.queued = None;
        {
            let mut inner = daemon.inner.lock().await;
            inner.phase = super::ConnPhase::Connecting;
            inner.target = Some(a.id.clone());
        }
        assert_eq!(err(daemon.replace_server(a.id.clone(), "trojan://pw@203.0.113.3:443".into()).await), "Disconnect from this server before you change its link");
        {
            let mut inner = daemon.inner.lock().await;
            inner.phase = super::ConnPhase::Off;
            inner.target = None;
        }
        assert!(daemon.inner.lock().await.profiles.iter().any(|p| p.id == a.id), "a refused edit left the server alone");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod backup_tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tunray-backup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn server(link: &str, group: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(link).unwrap();
        p.group = group.into();
        p
    }

    fn b64(bytes: &[u8]) -> String {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    #[tokio::test]
    async fn a_replace_keeps_the_old_files_as_bak() {
        let d = dir("replace");
        let old_profiles = serde_json::to_vec_pretty(&vec![server("trojan://pw@203.0.113.1:443?sni=a.example#Old", "Mine")]).unwrap();
        let old_subs = serde_json::to_vec_pretty(&vec![Subscription::new("s1".into(), "Old provider".into(), "https://example.com/old".into())]).unwrap();
        std::fs::write(d.join(PROFILES), &old_profiles).unwrap();
        std::fs::write(d.join(SUBSCRIPTIONS), &old_subs).unwrap();
        std::fs::write(d.join(SETTINGS), serde_json::to_vec_pretty(&Settings::default()).unwrap()).unwrap();
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let mut theirs = Settings::default();
        theirs.routing.rules.push(vpn_core::routing::Rule { id: "r1".into(), matcher: "domain:example.org".into(), action: vpn_core::routing::Action::Direct, enabled: true, preset: None });
        let new = vec![server("trojan://pw@203.0.113.2:443?sni=b.example#New", "Provider")];
        let subs = vec![Subscription::new("s2".into(), "Provider".into(), "https://example.com/new".into())];
        let file = serde_json::to_vec(&crate::backup::build(&new, &subs, &theirs, 0)).unwrap();
        let report = daemon.restore_backup(b64(&file), RestoreMode::Replace, false).await.unwrap();
        assert_eq!((report.servers_added, report.subs_added, report.rules_added), (1, 1, 1));
        assert!(report.notes.is_empty(), "{:?}", report.notes);
        let kept = report.kept.expect("the old list is saved first");
        let back = crate::backup::read(&std::fs::read(&kept).unwrap()).unwrap();
        assert_eq!(back.profiles.len(), 1, "restoring that file brings the old list back");
        let _ = std::fs::remove_file(&kept);
        let saved: Vec<Profile> = serde_json::from_slice(&std::fs::read(d.join(PROFILES)).unwrap()).unwrap();
        assert_eq!(saved, new);
        assert_eq!(std::fs::read(d.join("profiles.bak")).unwrap(), old_profiles);
        assert_eq!(std::fs::read(d.join("subscriptions.bak")).unwrap(), old_subs);
        assert!(d.join("settings.bak").exists(), "the old rules are kept as settings.bak");
        let settings: Settings = serde_json::from_slice(&std::fs::read(d.join(SETTINGS)).unwrap()).unwrap();
        assert_eq!(settings.routing.rules.len(), 1);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn a_bad_file_changes_nothing() {
        let d = dir("bad");
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        daemon.inner.lock().await.profiles.push(server("trojan://pw@203.0.113.1:443?sni=a.example#Mine", "g"));
        for (body, why) in [(b64(b"junk"), "isn't a TunRay backup"), ("@@@".to_string(), "isn't a TunRay backup"), (b64(br#"{"format":"tunray-backup","version":9}"#), "newer TunRay")] {
            let e = daemon.restore_backup(body, RestoreMode::Replace, true).await.unwrap_err().to_string();
            assert!(e.contains(why), "{e}");
        }
        assert_eq!(daemon.inner.lock().await.profiles.len(), 1);
        assert!(!d.join(PROFILES).exists());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn a_backup_is_saved_and_refused_while_a_file_is_held() {
        let d = dir("save");
        let out = d.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        daemon.inner.lock().await.profiles.push(server("trojan://pw@203.0.113.1:443?sni=a.example#Mine", "g"));
        let first = daemon.save_backup_to(&out).await.unwrap();
        let second = daemon.save_backup_to(&out).await.unwrap();
        assert_ne!(first, second, "a second backup in the same minute gets its own name");
        assert!(std::path::Path::new(&first).file_name().unwrap().to_string_lossy().starts_with("tunray-backup-"));
        let parsed = crate::backup::read(&std::fs::read(&first).unwrap()).unwrap();
        assert_eq!(parsed.profiles.len(), 1);
        assert!(!std::fs::read_to_string(&first).unwrap().contains(&daemon.inner.lock().await.creds.pass), "the local-port password stays out");
        drop(daemon);

        std::fs::write(d.join(PROFILES), b"[{broken").unwrap();
        let held = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let e = held.save_backup_to(&out).await.unwrap_err().to_string();
        assert!(e.contains("profiles.json couldn't be read"), "{e}");
        drop(held);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod sub_option_tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tunray-subopt-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[tokio::test]
    async fn a_bad_filter_or_user_agent_is_refused_and_changes_nothing() {
        let d = dir("edit");
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        daemon.inner.lock().await.subs.push(Subscription::new("s1".into(), "Provider".into(), "https://example.com/sub".into()));
        let opts = |ua: Option<&str>, f: Option<&str>| SubOptions { user_agent: ua.map(String::from), filter: f.map(String::from), entry: None, device_id: None };
        let e = daemon.edit_sub("s1".into(), Some("Renamed".into()), None, None, opts(None, Some("(open"))).await.unwrap_err();
        assert_eq!(e.to_string(), "That name filter isn't a pattern TunRay can read");
        assert!(daemon.edit_sub("s1".into(), None, None, None, opts(Some("bad\nagent"), None)).await.is_err());
        assert_eq!(daemon.inner.lock().await.subs[0].name, "Provider", "a refused edit changed the name");
        daemon.edit_sub("s1".into(), None, None, None, opts(Some(" clash.meta "), Some("!info"))).await.unwrap();
        {
            let inner = daemon.inner.lock().await;
            assert_eq!((inner.subs[0].user_agent.as_deref(), inner.subs[0].filter.as_deref()), (Some("clash.meta"), Some("!info")));
        }
        let snap = daemon.snapshot().await;
        assert_eq!(snap.subs[0].filter.as_deref(), Some("!info"));
        daemon.edit_sub("s1".into(), None, None, None, opts(Some(""), Some(" "))).await.unwrap();
        let inner = daemon.inner.lock().await;
        assert!(inner.subs[0].user_agent.is_none() && inner.subs[0].filter.is_none(), "empty values go back to the defaults");
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn an_entry_server_is_checked_rides_along_and_follows_its_server() {
        let d = dir("entry");
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let mut member = vpn_core::parse::parse_link("vless://1f9d2b38-5c44-4a33-9a8e-6d2f2a1c7b10@203.0.113.1:443?security=tls#m").unwrap();
        member.group = "Provider".into();
        let keys = vpn_core::warp::Keys { private_key: "a2V5".into(), public_key: "cHVi".into(), address: vec!["172.16.0.2/32".into()], ..Default::default() };
        let warp = vpn_core::warp::profile(&keys, "WARP", &vpn_core::warp::Options { http2: true, sni: "chatgpt.com".into(), ..Default::default() });
        let (mid, wid) = (member.id.clone(), warp.id.clone());
        {
            let mut inner = daemon.inner.lock().await;
            inner.subs.push(Subscription::new("s1".into(), "Provider".into(), "https://example.com/sub".into()));
            inner.profiles.extend([member, warp]);
        }
        let entry = |e: &str| SubOptions { entry: Some(e.into()), ..Default::default() };
        let e = daemon.edit_sub("s1".into(), None, None, None, entry(&mid)).await.unwrap_err();
        assert_eq!(e.to_string(), "Pick a server from outside this subscription as its entry");
        assert!(daemon.edit_sub("s1".into(), None, None, None, entry("missing")).await.is_err());
        daemon.edit_sub("s1".into(), None, None, None, entry(&wid)).await.unwrap();
        {
            let inner = daemon.inner.lock().await;
            let m = inner.profiles.iter().find(|p| p.id == mid).unwrap();
            assert_eq!(vpn_core::chain::entry_of(&inner.with_entry(m)).map(|e| e.id), Some(wid.clone()));
            assert!(vpn_core::chain::entry_of(m).is_none(), "the saved server stays as it was");
            assert!(inner.is_entry(&wid));
        }
        daemon.remove(vec![wid.clone()]).await.unwrap();
        assert!(daemon.inner.lock().await.subs[0].entry.is_none(), "a removed entry server is cleared");
        daemon.edit_sub("s1".into(), None, None, None, entry("")).await.unwrap();
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn imported_subscriptions_keep_their_servers_apart() {
        let server = |n: u8, group: &str| {
            let mut p = vpn_core::parse::parse_link(&format!("trojan://pw@203.0.113.{n}:443#{n}")).unwrap();
            p.group = group.into();
            p
        };
        let sub = |name: &str, url: &str| Subscription::new(name.into(), name.into(), url.into());
        let mut subs = vec![sub("import_sub", "https://a.example/1"), sub("Mine", "https://b.example/2")];
        let mut report = ImportReport {
            profiles: vec![server(1, "import_sub"), server(2, "import_sub 2"), server(3, "From v2rayN")],
            subscriptions: vec![("import_sub".into(), "https://c.example/3".into()), ("import_sub 2".into(), "https://b.example/2".into())],
            ..Default::default()
        };
        assert_eq!(add_subs(&mut subs, &mut report), 1);
        assert_eq!(subs.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["import_sub", "Mine", "import_sub 3"]);
        assert_eq!(report.profiles.iter().map(|p| p.group.as_str()).collect::<Vec<_>>(), ["import_sub 3", "Mine", "From v2rayN"]);
    }

    #[tokio::test]
    async fn the_providers_answer_beats_a_blocked_route() {
        use futures::FutureExt;
        let refused = || anyhow::Error::from(vpn_core::parse::SubRefused { status: 503, said: Some("empty_pool".into()), device: None });
        let blocked = || anyhow::anyhow!("tls handshake eof");
        let (a, b) = (
            std::future::ready(Err::<(), _>(refused())).boxed(),
            async {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                Err(blocked())
            }
            .boxed(),
        );
        assert_eq!(super::first_answer([a, b].into_iter()).await.unwrap_err().to_string(), "The provider answered with an error (HTTP 503): empty_pool");
        let (a, b) = (
            std::future::ready(Err::<(), _>(blocked())).boxed(),
            async {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                Err(refused())
            }
            .boxed(),
        );
        assert!(super::first_answer([a, b].into_iter()).await.unwrap_err().is::<vpn_core::parse::SubRefused>());
        let (a, b) = (
            std::future::ready(Err(refused())).boxed(),
            async {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                Ok(7)
            }
            .boxed(),
        );
        assert_eq!(super::first_answer([a, b].into_iter()).await.unwrap(), 7);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_refused_subscription_shows_the_providers_words_and_not_its_address() {
        use std::io::{Read, Write};
        let d = dir("refused");
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let (status, body) = if req.starts_with("GET /none") {
                    ("200 OK", "")
                } else if req.starts_with("GET /mirror") {
                    ("200 OK", "# This mirror is temporarily unavailable.\n")
                } else if req.starts_with("GET /gone") {
                    ("404 Not Found", "")
                } else if req.starts_with("GET /page") {
                    ("502 Bad Gateway", "<html>x</html>")
                } else {
                    ("503 Service Unavailable", "No servers (empty_pool)\n")
                };
                let _ = write!(c, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        for (id, path, want) in [
            ("s1", "secret", "The provider answered with an error (HTTP 503): No servers (empty_pool)"),
            ("s2", "page", "The provider answered with an error (HTTP 502)"),
            ("s3", "none", super::EMPTY_SUB),
            ("s4", "mirror", "The provider sent no servers: This mirror is temporarily unavailable."),
        ] {
            daemon.inner.lock().await.subs.push(Subscription::new(id.into(), id.into(), format!("http://127.0.0.1:{port}/{path}")));
            assert_eq!(daemon.update_sub(id).await.error.as_deref(), Some(want));
        }
        daemon.inner.lock().await.subs.clear();
        // Adding one whose provider has nothing right now keeps it. One the provider doesn't know isn't kept.
        let url = |path: &str| ImportSource::Url { url: format!("http://127.0.0.1:{port}/{path}"), device_id: false, name: None };
        assert!(daemon.import(url("mirror"), None).await.unwrap().waiting.unwrap().contains("temporarily unavailable"));
        assert!(daemon.import(url("secret"), None).await.unwrap().waiting.is_some());
        assert!(daemon.import(url("gone"), None).await.is_err());
        assert_eq!(daemon.inner.lock().await.subs.len(), 2);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn changes_made_during_a_download_count() {
        use std::io::{Read, Write};
        let d = dir("midway");
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    let n = c.read(&mut buf).unwrap_or(0);
                    let host = if buf[..n].starts_with(b"GET /new") { 2 } else { 1 };
                    std::thread::sleep(std::time::Duration::from_millis(600));
                    let body = format!("ss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.{host}:8388#One\n");
                    let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                });
            }
        });
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let url = |path: &str| format!("http://127.0.0.1:{port}/{path}");
        for id in ["gone", "renamed", "moved"] {
            daemon.inner.lock().await.subs.push(Subscription::new(id.into(), id.into(), url("old")));
        }
        let start = |id: &'static str| {
            let daemon = daemon.clone();
            tokio::spawn(async move { daemon.update_sub(id).await })
        };
        let downloading = async |id: &str| {
            while !daemon.inner.lock().await.updating.contains(id) {
                tokio::time::sleep(std::time::Duration::from_millis(5)).await;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        };
        let groups = async || daemon.inner.lock().await.profiles.iter().map(|p| (p.group.clone(), p.address.clone())).collect::<Vec<_>>();

        let run = start("gone");
        downloading("gone").await;
        daemon.remove_sub("gone".into(), true).await.unwrap();
        assert_eq!(run.await.unwrap().error.as_deref(), Some("That subscription no longer exists"));
        assert!(groups().await.is_empty(), "a removed subscription's servers don't come back");
        assert!(daemon.inner.lock().await.updating.is_empty());

        let run = start("renamed");
        downloading("renamed").await;
        daemon.edit_sub("renamed".into(), Some("New name".into()), None, None, SubOptions::default()).await.unwrap();
        assert_eq!(run.await.unwrap().name, "New name");
        assert_eq!(groups().await, [("New name".to_string(), "192.0.2.1".to_string())]);

        let run = start("moved");
        downloading("moved").await;
        daemon.edit_sub("moved".into(), None, Some(url("new")), None, SubOptions::default()).await.unwrap();
        assert_eq!(run.await.unwrap().error, None);
        assert_eq!(groups().await[1], ("moved".to_string(), "192.0.2.2".to_string()), "the list comes from the new address");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_saved_empty_subscription_fills_in_by_itself() {
        use std::io::{Read, Write};
        use std::sync::atomic::{AtomicBool, Ordering};
        let d = dir("waiting");
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let filled = std::sync::Arc::new(AtomicBool::new(false));
        let seen = filled.clone();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let _ = c.read(&mut [0u8; 4096]);
                let body = if seen.load(Ordering::SeqCst) { "ss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8388#One\n" } else { "# Refresh later.\n" };
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        assert!(daemon.import(ImportSource::Url { url: format!("http://127.0.0.1:{port}/sub"), device_id: false, name: None }, None).await.unwrap().waiting.is_some());
        filled.store(true, Ordering::SeqCst);
        daemon.auto_update_subs().await;
        let inner = daemon.inner.lock().await;
        assert_eq!((inner.profiles.len(), inner.subs.len(), inner.subs[0].error.as_deref()), (1, 1, None));
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_device_id_goes_out_only_when_asked_for() {
        use std::io::{Read, Write};
        let d = dir("hwid");
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(std::collections::BTreeSet::<String>::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_ascii_lowercase();
                let id = req.lines().find_map(|l| l.strip_prefix("x-hwid: ")).map(String::from);
                let real = "ss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8388#One";
                let (head, body) = match (&id, req.starts_with("get /full"), req.starts_with("get /pasarguard")) {
                    (None, _, true) => ("403 Forbidden", "{\"detail\":\"HWID header required\"}"),
                    (None, ..) => ("404 Not Found\r\nx-hwid-active: true\r\nx-hwid-not-supported: true", ""),
                    (Some(_), true, _) => ("200 OK\r\nx-hwid-max-devices-reached: true", "ss://YWVzLTI1Ni1nY206cGFzcw@0.0.0.0:1#Limit%20reached"),
                    (Some(_), ..) => ("200 OK", real),
                };
                log.lock().unwrap().extend(id);
                let _ = write!(c, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let url = |path: &str, device_id: bool| ImportSource::Url { url: format!("http://127.0.0.1:{port}/{path}"), device_id, name: Some("Work".into()) };
        use vpn_core::parse::DeviceLimit;
        for path in ["sub", "pasarguard"] {
            assert_eq!(daemon.import(url(path, false), None).await.unwrap_err().to_string(), DeviceLimit::NeedsId.says());
        }
        assert!(seen.lock().unwrap().is_empty() && !d.join("device-id.json").exists());
        assert_eq!(daemon.import(url("sub", true), None).await.unwrap().added, 1);
        assert_eq!(daemon.import(url("full", true), None).await.unwrap_err().to_string(), DeviceLimit::Full.says());
        {
            let inner = daemon.inner.lock().await;
            assert!(inner.subs.len() == 1 && inner.subs[0].device_id && inner.subs[0].name == "Work");
        }
        {
            let ids = seen.lock().unwrap();
            assert_eq!(ids.len(), 1, "the same id each time: {ids:?}");
            assert!(ids.iter().all(|i| i.len() == 32 && i.bytes().all(|b| b.is_ascii_hexdigit())));
        }
        assert!(d.join("device-id.json").exists());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn an_update_sends_the_user_agent_and_keeps_only_matching_names() {
        use std::io::{Read, Write};
        let d = dir("ua");
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let log = seen.clone();
        std::thread::spawn(move || {
            for mut c in server.incoming().flatten() {
                let mut buf = [0u8; 4096];
                let n = c.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                if let Some(ua) = req.lines().find_map(|l| l.strip_prefix("user-agent: ").or_else(|| l.strip_prefix("User-Agent: "))) {
                    log.lock().unwrap().push(ua.to_string());
                }
                let body = "ss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8388#Keep%201\nss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8389#Drop%20me\nss://YWVzLTI1Ni1nY206cGFzcw@192.0.2.1:8390#Keep%202\n";
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            }
        });
        let daemon = Daemon::new(d.clone(), CoreStore::new(d.join("cores")));
        let mut sub = Subscription::new("s1".into(), "Provider".into(), format!("http://127.0.0.1:{port}/sub"));
        sub.user_agent = Some("clash.meta/1.18".into());
        sub.filter = Some("!drop".into());
        daemon.inner.lock().await.subs.push(sub);
        let up = daemon.update_sub("s1").await;
        assert_eq!((up.error.as_deref(), up.added, up.filtered, up.total), (None, 2, 1, 2), "{up:?}");
        assert!(seen.lock().unwrap().iter().all(|ua| ua == "clash.meta/1.18"), "{:?}", seen.lock().unwrap());
        assert!(!seen.lock().unwrap().is_empty());
        // A filter that matches nothing is reported and leaves the servers as they were.
        daemon.edit_sub("s1".into(), None, None, None, SubOptions { user_agent: Some(String::new()), filter: Some("nothing-like-this".into()), entry: None, device_id: None }).await.unwrap();
        let up = daemon.update_sub("s1").await;
        assert_eq!(up.error.as_deref(), Some("None of its servers match the name filter"));
        assert_eq!(daemon.inner.lock().await.profiles.iter().filter(|p| p.group == "Provider").count(), 2);
        assert!(seen.lock().unwrap().last().is_some_and(|ua| ua.starts_with("TunRay/")), "the default comes back");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod retest_tests {
    use super::*;

    fn daemon(tag: &str) -> (PathBuf, Arc<Daemon>) {
        let d = std::env::temp_dir().join(format!("tunray-retest-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let daemon = Daemon::new(d.clone(), vpn_core::xray::core::CoreStore::new(d.join("cores")));
        (d, daemon)
    }

    fn server(n: u8) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("vless://11111111-2222-3333-4444-555555555555@198.51.100.{n}:443?type=tcp&security=none#s{n}")).unwrap();
        p.group = "G".into();
        p
    }

    fn background_run(live: &str, ids: &[&str]) -> Testing {
        Testing { background: Some(live.into()), ..Testing::new(TestKind::Real, ids.iter().map(|s| s.to_string()), 4) }
    }

    #[tokio::test]
    async fn retest_settings_start_at_15_minutes_and_snap_to_an_offered_interval() {
        let (d, daemon) = daemon("settings");
        let mut v = daemon.settings().await;
        assert_eq!((v["retest_minutes"].as_u64(), v["switch_to_faster"].as_bool()), (Some(15), Some(false)));
        for (asked, kept) in [(15, 15), (20, 30), (31, 60), (600, 60), (0, 0)] {
            v["retest_minutes"] = asked.into();
            assert_eq!(daemon.set_settings(v.clone()).await.unwrap()["retest_minutes"].as_u64(), Some(kept), "{asked}");
        }
        let mut old: Settings = serde_json::from_str(r#"{"auto_switch":true}"#).unwrap();
        old.upgrade();
        assert_eq!((old.retest_minutes, old.switch_to_faster), (15, false), "files from before the new default get it once");
        let mut off: Settings = serde_json::from_str(r#"{"retest_minutes":0,"settings_rev":1}"#).unwrap();
        off.upgrade();
        assert_eq!(off.retest_minutes, 0, "turned off after the new default, it stays off");
        let mut own: Settings = serde_json::from_str(r#"{"test_concurrency":8}"#).unwrap();
        own.upgrade();
        assert_eq!((off.test_concurrency, own.test_concurrency), (AT_ONCE, 8), "a number the user picked stays");
        assert!(!own.fixed_ports);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn the_users_test_takes_over_a_background_run() {
        let (d, daemon) = daemon("join");
        let (a, b) = (server(1), server(2));
        daemon.inner.lock().await.profiles.extend([a.clone(), b.clone()]);
        // It's cancelled, since it goes a few servers at a time, and the user's test starts right after it.
        daemon.inner.lock().await.testing = Some(background_run(&a.id, &[&a.id]));
        daemon.test(Some(vec![b.id.clone()]), TestKind::Real, None).await.unwrap();
        {
            let inner = daemon.inner.lock().await;
            let t = inner.testing.as_ref().unwrap();
            assert!(t.cancel.is_cancelled());
            assert_eq!(t.next.iter().map(|n| (&n.kind, n.ids.clone())).collect::<Vec<_>>(), [(&TestKind::Real, Some(vec![b.id.clone()]))]);
        }
        // The same goes for another kind.
        daemon.inner.lock().await.testing = Some(background_run(&a.id, &[&a.id]));
        assert!(daemon.snapshot().await.testing.unwrap().background);
        daemon.test(None, TestKind::Ping, None).await.unwrap();
        let inner = daemon.inner.lock().await;
        let t = inner.testing.as_ref().unwrap();
        assert!(t.cancel.is_cancelled());
        assert_eq!(t.next.first().map(|n| n.kind.clone()), Some(TestKind::Ping));
        drop(inner);
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn nothing_runs_or_moves_while_disconnected() {
        let (d, daemon) = daemon("off");
        let (a, b) = (server(1), server(2));
        {
            let mut inner = daemon.inner.lock().await;
            inner.profiles.extend([a.clone(), b.clone()]);
            inner.settings.retest_minutes = 15;
            inner.settings.switch_to_faster = true;
            inner.since = Some(1);
            inner.results.entry(a.id.clone()).or_default().real = Some(LastResult::Ok { ms: 2000 });
            inner.results.entry(b.id.clone()).or_default().real = Some(LastResult::Ok { ms: 100 });
        }
        daemon.maybe_retest().await;
        assert!(daemon.inner.lock().await.testing.is_none(), "off: no background run");
        daemon.move_if_faster(a.id.clone(), vec![a.id.clone(), b.id.clone()]).await;
        assert_eq!(daemon.inner.lock().await.phase, ConnPhase::Off, "off: no move");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn traffic_is_watched_per_connection_and_forgotten_after_a_disconnect() {
        use std::sync::atomic::Ordering::SeqCst;
        let (d, daemon) = daemon("traffic");
        daemon.watch_traffic(false);
        assert_eq!(daemon.traffic_watchers.load(SeqCst), 0, "never below zero");
        daemon.watch_traffic(true);
        daemon.watch_traffic(true);
        daemon.watch_traffic(false);
        assert_eq!(daemon.traffic_watchers.load(SeqCst), 1);
        daemon.traffic.lock().unwrap().1 = Some(TrafficTotals { up_total: 10, down_total: 20 });
        assert_eq!(daemon.snapshot().await.conn.traffic, Some(TrafficTotals { up_total: 10, down_total: 20 }));
        let mut events = daemon.events.subscribe();
        daemon.tick_traffic().await;
        assert!(daemon.snapshot().await.conn.traffic.is_none(), "off: the next connection counts from zero");
        assert!(events.try_recv().is_err(), "nothing to read while off");
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test]
    async fn a_disconnect_stops_the_background_run_and_clears_the_totals() {
        let (d, daemon) = daemon("disconnect");
        let a = server(1);
        daemon.inner.lock().await.profiles.push(a.clone());
        daemon.inner.lock().await.testing = Some(background_run(&a.id, &[&a.id]));
        daemon.traffic.lock().unwrap().1 = Some(TrafficTotals { up_total: 10, down_total: 20 });
        // disconnect() itself also restores the Windows proxy, which a test must not touch, so this calls its part.
        daemon.end_connected_work(&*daemon.inner.lock().await);
        assert!(daemon.inner.lock().await.testing.as_ref().unwrap().cancel.is_cancelled());
        assert!(daemon.snapshot().await.conn.traffic.is_none());
        // A test the user started keeps going.
        let mut theirs = background_run(&a.id, &[&a.id]);
        theirs.background = None;
        daemon.inner.lock().await.testing = Some(theirs);
        daemon.end_connected_work(&*daemon.inner.lock().await);
        assert!(!daemon.inner.lock().await.testing.as_ref().unwrap().cancel.is_cancelled());
        drop(daemon);
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod left_session {
    use super::*;

    fn server(n: u8, name: &str) -> Profile {
        let mut p = vpn_core::parse::parse_link(&format!("vless://11111111-2222-3333-4444-555555555555@198.51.100.{n}:443?type=tcp&security=none#{name}")).unwrap();
        p.id = format!("id{n}");
        p
    }

    #[test]
    fn finds_the_server_by_name() {
        let list = [server(1, "Kansas"), server(2, "Tokyo")];
        assert_eq!(left_server(&list, None, "Tokyo").as_deref(), Some("id2"));
        assert_eq!(left_server(&list, None, "Paris"), None);
        assert_eq!(left_server(&list, None, ""), None);
    }

    #[test]
    fn prefers_the_last_server_among_equal_names() {
        let list = [server(1, "Same"), server(2, "Same"), server(3, "Other")];
        assert_eq!(left_server(&list, Some("id2"), "Same").as_deref(), Some("id2"));
        assert_eq!(left_server(&list, Some("id3"), "Same").as_deref(), Some("id1"));
    }
}
