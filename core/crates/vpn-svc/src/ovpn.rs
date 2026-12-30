// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! VPN mode through OpenVPN. The service makes TunRay's Wintun adapter with the pinned wintun.dll, writes the
//! sanitised config plus its own lines into its protected folder, and runs openvpn.exe as a contained child. Ready
//! means OpenVPN said "Initialization Sequence Completed". The caller then checks a real request through the adapter.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{broadcast, oneshot, watch};
use vpn_core::netenv;
use vpn_core::openvpn::{self, LineState};
use vpn_core::xray::process::{CoreEvent, contain, free_ports, hide_window};
use vpn_svc::proto::StartStage;

const READY_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a stop waits for OpenVPN to exit on its own before killing it.
const GRACE: Duration = Duration::from_millis(1500);
const CONFIG: &str = "openvpn.ovpn";
const MGMT: &str = "management.txt";
const AUTH: &str = "auth.txt";
/// The server's address while connected, so a crash can still remove the host route OpenVPN added.
const REMOTE: &str = "remote.txt";
/// The host routes TunRay added itself, one address per line, for the same cleanup.
const ROUTES: &str = "routes.txt";
const FILES: [&str; 5] = [CONFIG, MGMT, AUTH, REMOTE, ROUTES];
/// How often a server may refuse the sign-in without a reason before the start ends. Busy servers and shared accounts
/// at their device limit refuse one try and take the next.
const REFUSALS: u32 = 3;
/// Said when every server address went quiet or refused, so the start ends long before READY_TIMEOUT.
const NO_ANSWER: &str = vpn_svc::proto::OVPN_NO_ANSWER;

/// TunRay's adapter, held open for the whole session; closing it removes the adapter. On Linux and macOS OpenVPN makes
/// and removes it.
struct Adapter {
    #[cfg(windows)]
    handle: usize,
    #[cfg(windows)]
    close: unsafe extern "system" fn(*mut core::ffi::c_void),
    #[cfg(not(windows))]
    name: &'static str,
    /// The adapter's network LUID, for setting its interface options directly.
    #[cfg(windows)]
    luid: u64,
}

#[cfg(windows)]
impl Drop for Adapter {
    fn drop(&mut self) {
        // SAFETY: the handle came from WintunCreateAdapter in the same library and is closed exactly once.
        unsafe { (self.close)(self.handle as *mut core::ffi::c_void) }
    }
}

#[cfg(windows)]
fn create_adapter(wintun: &Path, name: &'static str) -> Result<Adapter> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    type Create = unsafe extern "system" fn(*const u16, *const u16, *const u8) -> *mut core::ffi::c_void;
    type Close = unsafe extern "system" fn(*mut core::ffi::c_void);
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    // SAFETY: the DLL is TunRay's hash-checked wintun.dll, and the two exports have these signatures in its public header.
    unsafe {
        let lib = LoadLibraryExW(wide(wintun.as_os_str()).as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH);
        if lib.is_null() {
            bail!("wintun.dll couldn't be loaded: {}", std::io::Error::last_os_error());
        }
        type GetLuid = unsafe extern "system" fn(*mut core::ffi::c_void, *mut u64);
        let create = GetProcAddress(lib, c"WintunCreateAdapter".as_ptr().cast()).context("wintun.dll has no WintunCreateAdapter")?;
        let close = GetProcAddress(lib, c"WintunCloseAdapter".as_ptr().cast()).context("wintun.dll has no WintunCloseAdapter")?;
        let get_luid = GetProcAddress(lib, c"WintunGetAdapterLUID".as_ptr().cast()).context("wintun.dll has no WintunGetAdapterLUID")?;
        let create: Create = std::mem::transmute(create);
        let close: Close = std::mem::transmute(close);
        let get_luid: GetLuid = std::mem::transmute(get_luid);
        let h = create(wide(name.as_ref()).as_ptr(), wide("TunRay".as_ref()).as_ptr(), std::ptr::null());
        if h.is_null() {
            bail!("The VPN adapter couldn't be created: {}", std::io::Error::last_os_error());
        }
        let mut luid = 0u64;
        get_luid(h, &mut luid);
        Ok(Adapter { handle: h as usize, close, luid })
    }
}

#[cfg(not(windows))]
fn create_adapter(_wintun: &Path, name: &'static str) -> Result<Adapter> {
    Ok(Adapter { name })
}

pub struct OvpnRun {
    pub events: broadcast::Sender<CoreEvent>,
    adapter: Option<Adapter>,
    kill: Option<oneshot::Sender<()>>,
    exited: watch::Receiver<bool>,
    mgmt: (u16, String),
    work: PathBuf,
    remote: Arc<Mutex<Option<String>>>,
    /// The lookup rule this session set, removed on stop (or by its guard if the session is dropped).
    dns_rule: Option<DnsRule>,
    host_routes: Option<HostRoutes>,
    /// Lookups and IPv6 held inside the tunnel, when OpenVPN runs alone.
    #[cfg(not(windows))]
    guard: Option<crate::hostnet::LeakGuard>,
    /// The config OpenVPN runs and the options the server pushed, to tell whether it carries all traffic.
    runtime: String,
    pushed: Arc<Mutex<Option<String>>>,
}

fn random_secret() -> String {
    vpn_core::xray::config::Credentials::random().pass
}

/// Removes a host route towards a server, when the run that added it couldn't remove it itself.
#[cfg(not(windows))]
fn remove_host_route(ip: &str) {
    if let Ok(ip) = ip.parse() {
        crate::hostnet::remove_host_route(ip);
    }
}

#[cfg(windows)]
fn remove_host_route(ip: &str) {
    let mut cmd = std::process::Command::new(std::env::var("SystemRoot").map(|r| format!("{r}\\System32\\route.exe")).unwrap_or_else(|_| "route.exe".into()));
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(_)) => cmd.args(["delete", ip, "mask", "255.255.255.255"]),
        Ok(std::net::IpAddr::V6(_)) => cmd.args(["delete", &format!("{ip}/128")]),
        Err(_) => return,
    };
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
    let _ = cmd.output();
}

/// Cleans up after a service crash that left OpenVPN's files or host route behind.
pub fn recover(work: &Path) {
    if recover_routes(work) {
        tracing::warn!("removed the host routes an earlier OpenVPN session left");
    }
    if let Ok(ip) = std::fs::read_to_string(work.join(REMOTE)) {
        remove_host_route(ip.trim());
        tracing::warn!("removed the host route an earlier OpenVPN session left");
    }
    // A lookup rule can be left without any file (the service ended while OpenVPN was still connecting). Only
    // TunRay's own rule is touched, and on a thread, since PowerShell takes about a second.
    if cfg!(windows) {
        let epoch = rule_epoch();
        std::thread::spawn(move || remove_rule_unless_newer(epoch));
    }
    for f in FILES {
        let _ = std::fs::remove_file(work.join(f));
    }
}

/// Removes the host routes listed by a `HostRoutes` in `work` that a crash left behind. True when there was a list.
pub fn recover_routes(work: &Path) -> bool {
    let Ok(ips) = std::fs::read_to_string(work.join(ROUTES)) else { return false };
    ips.lines().for_each(|ip| remove_host_route(ip.trim()));
    let _ = std::fs::remove_file(work.join(ROUTES));
    true
}

/// The exit of the OpenVPN started last, so a cleanup after a dropped start can wait until the killed process is gone.
static LAST_EXIT: Mutex<Option<watch::Receiver<bool>>> = Mutex::new(None);

/// After a start that was dropped before `OvpnRun::stop` could run (cancelled, or ended by Xray failing first): waits up
/// to 3 s for the killed OpenVPN to exit, then removes the host route it added towards its server and its files, the
/// sign-in file among them. `routes.txt` is left to `HostRoutes`, which removes it when dropped.
pub async fn clean_up_dropped(work: &Path) {
    let exit = LAST_EXIT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(mut exited) = exit {
        let _ = tokio::time::timeout(Duration::from_secs(3), async { while !*exited.borrow() && exited.changed().await.is_ok() {} }).await;
    }
    let work = work.to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        if let Ok(ip) = std::fs::read_to_string(work.join(REMOTE)) {
            remove_host_route(ip.trim());
            tracing::info!("removed the host route of an OpenVPN start that didn't finish");
        }
        for f in [CONFIG, MGMT, AUTH, REMOTE] {
            let _ = std::fs::remove_file(work.join(f));
        }
    })
    .await;
}

/// Looks up every server name in the config at once, IPv4 and IPv6, each for at most 3 s. A name that fails gets an
/// empty list. Literal addresses come back as they are.
pub async fn resolve_remotes(clean: &str) -> Vec<(String, Vec<std::net::IpAddr>)> {
    let mut hosts: Vec<String> = clean
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next() == Some("remote")).then(|| w.next().map(str::to_string)).flatten()
        })
        .collect();
    let mut seen = Vec::new();
    hosts.retain(|h| {
        !seen.contains(h) && {
            seen.push(h.clone());
            true
        }
    });
    let lookups = hosts.into_iter().map(|h| async move {
        if let Ok(ip) = h.parse::<std::net::IpAddr>() {
            return (h, vec![ip]);
        }
        let found = match crate::lookup::remembered(&h) {
            Some(ips) => ips,
            None => crate::lookup::lookup(&h, Duration::from_secs(3)).await.unwrap_or_default(),
        };
        (h, found)
    });
    join_all(lookups).await
}

/// Sends OpenVPN's hello to every server address of a pinned config at once, and gives the position of the `remote`
/// line that answered first within `limit`. None when no address answers, or there is only one.
pub async fn first_to_answer(pinned: &str, limit: Duration) -> Option<usize> {
    use vpn_core::tester::{Outcome, hello_openvpn};
    let remotes = openvpn::pinnable_remotes(pinned)?;
    if remotes.len() < 2 {
        return None;
    }
    let config: Arc<str> = pinned.into();
    let mut set = tokio::task::JoinSet::new();
    for (i, r) in remotes.into_iter().enumerate() {
        let Ok(ip) = r.host.parse::<std::net::IpAddr>() else { continue };
        let config = config.clone();
        set.spawn(async move { (i, hello_openvpn(&config, (ip, r.port).into(), r.udp, limit).await) });
    }
    // Dropping the set ends the hellos still waiting.
    tokio::time::timeout(limit, async {
        while let Some(done) = set.join_next().await {
            if let Ok((i, Outcome::Reachable { .. })) = done {
                return Some(i);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
}

async fn join_all<F: std::future::Future + Send + 'static>(futs: impl Iterator<Item = F>) -> Vec<F::Output>
where
    F::Output: Send + 'static,
{
    let handles: Vec<_> = futs.map(tokio::spawn).collect();
    let mut out = Vec::with_capacity(handles.len());
    for h in handles {
        if let Ok(v) = h.await {
            out.push(v);
        }
    }
    out
}

/// Host routes (/32, or /128 for IPv6) to a server's addresses through the adapter Windows uses for them now, the
/// real one. Added before Xray's routes exist, so the server's own packets never enter Xray's adapter: OpenVPN's while
/// both start together (OpenVPN adds the same route later, finds it there, and carries on), and Hysteria2's in VPN
/// mode. Removed when dropped, and listed in `work` so a crash can't leave them.
pub struct HostRoutes {
    #[cfg(windows)]
    rows: Vec<windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPFORWARD_ROW2>,
    /// The addresses whose route this added. A route that was there already isn't TunRay's to remove.
    owned: Vec<std::net::IpAddr>,
    work: PathBuf,
}

impl HostRoutes {
    /// Fails, removing what it added, unless every address got its route. The list for a crash names every address
    /// while routes go in, then only those whose route this added, so the cleanup never removes someone else's.
    pub fn add(work: &Path, ips: &[std::net::IpAddr]) -> Result<HostRoutes> {
        std::fs::create_dir_all(work)?;
        std::fs::write(work.join(ROUTES), list(ips))?;
        #[allow(unused_mut)]
        let mut routes = HostRoutes {
            #[cfg(windows)]
            rows: Vec::new(),
            owned: Vec::new(),
            work: work.to_path_buf(),
        };
        for ip in ips {
            routes.add_one(*ip)?;
        }
        if routes.owned.is_empty() {
            let _ = std::fs::remove_file(work.join(ROUTES));
        } else {
            std::fs::write(work.join(ROUTES), list(&routes.owned))?;
        }
        Ok(routes)
    }

    #[cfg(windows)]
    fn add_one(&mut self, ip: std::net::IpAddr) -> Result<()> {
        use windows_sys::Win32::NetworkManagement::IpHelper::{CreateIpForwardEntry2, GetBestRoute2, InitializeIpForwardEntry, MIB_IPFORWARD_ROW2};
        use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6, SOCKADDR_INET};
        const ERROR_OBJECT_ALREADY_EXISTS: u32 = 5010;
        // SAFETY: plain IP Helper calls on rows and addresses owned here, zeroed and then filled as the API asks.
        unsafe {
            let mut dest: SOCKADDR_INET = std::mem::zeroed();
            let prefix = match ip {
                std::net::IpAddr::V4(v4) => {
                    dest.Ipv4.sin_family = AF_INET;
                    dest.Ipv4.sin_addr.S_un.S_addr = u32::from(v4).to_be();
                    32
                }
                std::net::IpAddr::V6(v6) => {
                    dest.Ipv6.sin6_family = AF_INET6;
                    dest.Ipv6.sin6_addr.u.Byte = v6.octets();
                    128
                }
            };
            let mut best: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
            let mut source: SOCKADDR_INET = std::mem::zeroed();
            let rc = GetBestRoute2(std::ptr::null(), 0, std::ptr::null(), &dest, 0, &mut best, &mut source);
            if rc != 0 {
                bail!("no route to the server {ip}: error {rc}");
            }
            let mut row: MIB_IPFORWARD_ROW2 = std::mem::zeroed();
            InitializeIpForwardEntry(&mut row);
            row.InterfaceLuid = best.InterfaceLuid;
            row.DestinationPrefix.Prefix = dest;
            row.DestinationPrefix.PrefixLength = prefix;
            row.NextHop = best.NextHop;
            row.Metric = 0;
            match CreateIpForwardEntry2(&row) {
                0 => {
                    self.rows.push(row);
                    self.owned.push(ip);
                }
                // Not ours to remove later.
                ERROR_OBJECT_ALREADY_EXISTS => {}
                rc => bail!("couldn't add the route to the server {ip}: error {rc}"),
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    fn add_one(&mut self, ip: std::net::IpAddr) -> Result<()> {
        if crate::hostnet::add_host_route(ip)? {
            self.owned.push(ip);
        }
        Ok(())
    }
}

/// Addresses one per line, as `recover_routes` reads them.
fn list(ips: &[std::net::IpAddr]) -> String {
    ips.iter().map(|ip| format!("{ip}\n")).collect()
}

impl Drop for HostRoutes {
    fn drop(&mut self) {
        #[cfg(windows)]
        for row in self.rows.drain(..) {
            // SAFETY: the row is one CreateIpForwardEntry2 accepted.
            unsafe { windows_sys::Win32::NetworkManagement::IpHelper::DeleteIpForwardEntry2(&row) };
        }
        #[cfg(not(windows))]
        self.owned.drain(..).for_each(crate::hostnet::remove_host_route);
        let _ = std::fs::remove_file(self.work.join(ROUTES));
    }
}

/// Told each step of a start, for the app to show.
pub type OnStage = Arc<dyn Fn(StartStage) + Send + Sync>;

/// How OpenVPN runs in VPN mode.
pub enum Role<'a> {
    /// Xray's TUN sits in front, so OpenVPN gets its own adapter and leaves routes and lookups to Xray.
    Fronted,
    /// On TunRay's adapter with every route, and lookups sent to these resolvers.
    Alone(&'a [String]),
}

/// `attempts`: how many server addresses there are. Each may go quiet or refuse once, and a single address twice, since
/// a first packet lost on a busy network shouldn't end the start when another app would just try again. More would
/// run into READY_TIMEOUT and lose the clearer "didn't answer".
#[allow(clippy::too_many_arguments)]
pub async fn start(bin_dir: &Path, wintun: &Path, work: &Path, clean: &str, auth: Option<(String, String)>, role: Role<'_>, attempts: usize, on_stage: OnStage) -> Result<OvpnRun> {
    let (fronted, dns) = match role {
        Role::Fronted => (true, &[][..]),
        Role::Alone(dns) => (false, dns),
    };
    std::fs::create_dir_all(work)?;
    // The lookup rule goes in while OpenVPN connects (PowerShell takes about a second, and Windows a moment more to
    // apply it), so lookups work as soon as the tunnel is up. Until then 1.1.1.1 answers over the normal route.
    let mut dns_rule = (!fronted && cfg!(windows)).then(|| {
        let dns = dns.to_vec();
        DnsRule { add: Some(std::thread::spawn(move || send_dns_to_tunnel(&dns))), epoch: rule_epoch() + 1 }
    });
    let name = if fronted { netenv::OVPN_ADAPTER } else { netenv::OWN_ADAPTER };
    #[cfg(windows)]
    let t0 = std::time::Instant::now();
    let adapter = create_adapter(wintun, name)?;
    #[cfg(windows)]
    {
        prepare_adapter(adapter.luid, if fronted { 50 } else { 1 });
        tracing::info!("OpenVPN's adapter is ready after {} ms", t0.elapsed().as_millis());
    }
    let pass = random_secret();
    std::fs::write(work.join(MGMT), format!("{pass}\n"))?;
    let auth_path = match &auth {
        Some((u, p)) => {
            std::fs::write(work.join(AUTH), format!("{u}\n{p}\n"))?;
            Some(work.join(AUTH))
        }
        None => None,
    };
    let port = free_ports(1)?[0];
    // Bare names: OpenVPN runs in this folder, and its config treats backslashes in quoted paths as escapes.
    let text = if fronted {
        openvpn::runtime_config_fronted(clean, name, port, MGMT, auth_path.as_ref().map(|_| AUTH))
    } else {
        openvpn::runtime_config(clean, name, port, MGMT, auth_path.as_ref().map(|_| AUTH), dns, true)
    };
    std::fs::write(work.join(CONFIG), &text)?;

    let mut cmd = tokio::process::Command::new(bin_dir.join(openvpn::PROGRAM));
    // OpenSSL looks for legacy.dll (BF-CBC and other old ciphers) in a fixed build path unless told otherwise.
    if cfg!(windows) {
        cmd.env("OPENSSL_MODULES", bin_dir);
    }
    cmd.arg("--config").arg(work.join(CONFIG)).current_dir(work).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let mut child = cmd.spawn().context("OpenVPN couldn't be started")?;
    contain(&child);

    let (events, _) = broadcast::channel(512);
    let (state_tx, mut state_rx) = tokio::sync::mpsc::unbounded_channel::<LineState>();
    let remote = Arc::new(Mutex::new(None::<String>));
    let tail = Arc::new(Mutex::new(Vec::<String>::new()));
    let pushed = Arc::new(Mutex::new(None::<String>));
    for reader in [child.stdout.take().map(|r| Box::new(r) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|r| Box::new(r) as _)].into_iter().flatten() {
        let (events, state_tx, remote, tail, work, pushed) = (events.clone(), state_tx.clone(), remote.clone(), tail.clone(), work.to_path_buf(), pushed.clone());
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                #[cfg(target_os = "macos")]
                if fronted
                    && l.contains("Initialization Sequence Completed")
                    && let Err(e) = crate::hostnet::add_own_default(netenv::OVPN_ADAPTER)
                {
                    tracing::warn!("OpenVPN's adapter got no default route: {e:#}");
                }
                if let Some(s) = openvpn::classify(&l) {
                    if let LineState::Remote(ip) = &s {
                        let _ = std::fs::write(work.join(REMOTE), ip);
                        *remote.lock().unwrap_or_else(|e| e.into_inner()) = Some(ip.clone());
                    }
                    let _ = state_tx.send(s);
                }
                if let Ok(mut t) = tail.lock() {
                    t.push(l.clone());
                    if t.len() > 12 {
                        t.remove(0);
                    }
                }
                // The lines that explain a failure go to svc.log too, where diagnostics can find them later.
                if ["ERROR", "WARNING", "AUTH", "Options error", "PUSH: Received", "Initialization Sequence", "TLS Error", "fatal"].iter().any(|m| l.contains(m)) {
                    tracing::info!("openvpn: {}", l.split("PUSH_REPLY,").next().unwrap_or(&l).trim());
                }
                // What the server pushed for routing, without the rest of the reply (it can carry an auth token).
                if let Some(reply) = openvpn::push_reply(&l) {
                    let routing: Vec<&str> = reply
                        .split(',')
                        .filter(|o| o.starts_with("route") || o.starts_with("redirect") || o.starts_with("dhcp-option DNS") || o.starts_with("ifconfig") || o.starts_with("block"))
                        .collect();
                    tracing::info!("openvpn pushed: {}", routing.join(", "));
                    // Kept for the route check. Only these options, never the token. A long reply comes in parts
                    // (push-continuation), so each part adds to the last.
                    let mut kept = pushed.lock().unwrap_or_else(|e| e.into_inner());
                    *kept = Some(match kept.take() {
                        Some(before) if !before.is_empty() => format!("{before},{}", routing.join(",")),
                        _ => routing.join(","),
                    });
                }
                let _ = events.send(CoreEvent::Log(format!("[openvpn] {l}")));
            }
        });
    }
    drop(state_tx);

    // One task owns the child: it reports the exit, or kills OpenVPN when asked.
    let (kill_tx, kill_rx) = oneshot::channel::<()>();
    let (exit_tx, exited) = watch::channel(false);
    *LAST_EXIT.lock().unwrap_or_else(|e| e.into_inner()) = Some(exited.clone());
    {
        let events = events.clone();
        tokio::spawn(async move {
            tokio::select! {
                s = child.wait() => {
                    let code = s.ok().and_then(|s| s.code());
                    let _ = events.send(CoreEvent::Exited { code, restarting: false, attempt: 0 });
                    let _ = events.send(CoreEvent::GaveUp { reason: format!("OpenVPN stopped (exit code {})", code.map_or("unknown".into(), |c| c.to_string())) });
                }
                _ = kill_rx => {
                    let _ = child.kill().await;
                }
            }
            let _ = exit_tx.send(true);
        });
    }

    let signed_in = auth.is_some();
    let run = OvpnRun {
        events,
        adapter: Some(adapter),
        kill: Some(kill_tx),
        exited,
        mgmt: (port, pass),
        work: work.to_path_buf(),
        remote,
        dns_rule: None,
        host_routes: None,
        #[cfg(not(windows))]
        guard: None,
        runtime: text,
        pushed,
    };
    let refused = std::sync::atomic::AtomicU32::new(0);
    let of = attempts.max(1);
    on_stage(StartStage::Address { n: 1, of: of as u32 });
    let outcome = tokio::time::timeout(READY_TIMEOUT, async {
        let mut exited = run.exited.clone();
        let mut quiet = 0;
        loop {
            tokio::select! {
                s = state_rx.recv() => match s {
                    Some(LineState::Ready) => return Ok(()),
                    Some(LineState::AuthFailed(why)) => {
                        let n = refused.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                        if let Some(e) = refusal(n, why.as_deref(), signed_in) {
                            return Err(e);
                        }
                        on_stage(StartStage::Refused { n: n + 1, of: REFUSALS });
                    }
                    Some(LineState::Fatal(why)) => bail!("OpenVPN stopped: {why}"),
                    Some(LineState::Remote(_)) => {}
                    // After a refusal, the sign-in of the next try still shows as that try.
                    Some(LineState::Answered) => {
                        if refused.load(std::sync::atomic::Ordering::SeqCst) == 0 {
                            on_stage(StartStage::SigningIn);
                        }
                    }
                    Some(LineState::NoAnswer) => {
                        quiet += 1;
                        if quiet >= quiet_limit(attempts) {
                            bail!("{NO_ANSWER}");
                        }
                        on_stage(StartStage::Address { n: (quiet % of) as u32 + 1, of: of as u32 });
                    }
                    None => bail!("OpenVPN exited before connecting"),
                },
                _ = exited.changed() => bail!("OpenVPN exited before connecting"),
            }
        }
    })
    .await;
    let failure = match outcome {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e),
        Err(_) if refused.load(std::sync::atomic::Ordering::SeqCst) > 0 => refusal(REFUSALS, None, signed_in),
        Err(_) => Some(anyhow::anyhow!("OpenVPN didn't finish connecting to the server within {} seconds", READY_TIMEOUT.as_secs())),
    };
    if let Some(e) = failure {
        let last = tail.lock().ok().and_then(|t| last_reason(t.iter()).cloned());
        run.stop().await;
        // Removed before the next start can add its own, once the add has finished.
        if let Some(r) = dns_rule.take() {
            let _ = tokio::task::spawn_blocking(move || r.remove()).await;
        }
        return Err(match last {
            Some(l) => anyhow::anyhow!("{e:#} (OpenVPN's last line: {})", l.trim()),
            None => e,
        });
    }
    let mut run = run;
    if let Some(mut r) = dns_rule.take() {
        // Joins a thread running PowerShell, so not on the runtime's own threads.
        run.dns_rule = tokio::task::spawn_blocking(move || {
            r.settle();
            r
        })
        .await
        .ok();
    }
    #[cfg(not(windows))]
    if let Some(ip) = dns.iter().find_map(|d| d.parse().ok()) {
        run.guard = tokio::task::spawn_blocking(move || crate::hostnet::LeakGuard::hold(name, ip, true)).await.ok();
    }
    // The sign-in file is only read at connect and renegotiation, so it stays in the protected folder until stop.
    Ok(run)
}

const NRPT_COMMENT: &str = "TunRay VPN mode";

/// The lookup rule an OpenVPN session sets, and the thread still adding it. Whatever ends the session, an early
/// return, a failed connect or a cancelled start, the rule goes too: otherwise every Windows lookup keeps going to
/// the tunnel's resolver over the normal network, which fails where that resolver is blocked.
struct DnsRule {
    add: Option<std::thread::JoinHandle<u64>>,
    /// Which add this is. A removal that runs late leaves a newer session's rule alone.
    epoch: u64,
}

impl DnsRule {
    /// Waits for the add to finish.
    fn settle(&mut self) {
        if let Some(t) = self.add.take()
            && let Ok(e) = t.join()
        {
            self.epoch = e;
        }
    }

    /// Removes the rule once the add has finished. Blocks for about a second.
    fn remove(mut self) {
        self.settle();
        remove_rule_unless_newer(self.epoch);
        std::mem::forget(self);
    }
}

impl Drop for DnsRule {
    fn drop(&mut self) {
        let (add, mut epoch) = (self.add.take(), self.epoch);
        note_removal(std::thread::spawn(move || {
            if let Some(t) = add
                && let Ok(e) = t.join()
            {
                epoch = e;
            }
            remove_rule_unless_newer(epoch);
        }));
    }
}

/// Rule removals a dropped session left running on their own threads.
static REMOVALS: Mutex<Vec<std::thread::JoinHandle<()>>> = Mutex::new(Vec::new());

fn note_removal(h: std::thread::JoinHandle<()>) {
    let mut g = REMOVALS.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|h| !h.is_finished());
    g.push(h);
}

/// Waits, up to 3 s, for the lookup rule of a dropped session (a cancelled start) to be removed, so the next start's
/// lookups don't all go to the old tunnel's resolver. True when a removal was still running.
pub async fn rule_removed() -> bool {
    let pending: Vec<_> = std::mem::take(&mut *REMOVALS.lock().unwrap_or_else(|e| e.into_inner())).into_iter().filter(|h| !h.is_finished()).collect();
    if pending.is_empty() {
        return false;
    }
    let t0 = std::time::Instant::now();
    let joined = tokio::time::timeout(
        Duration::from_secs(3),
        tokio::task::spawn_blocking(move || {
            for h in pending {
                let _ = h.join();
            }
        }),
    )
    .await;
    match joined {
        Ok(_) => tracing::info!("waited {} ms for the last start's lookup rule to go", t0.elapsed().as_millis()),
        Err(_) => tracing::warn!("the last start's lookup rule was still being removed after 3 s"),
    }
    true
}

/// Counts the rule adds, and orders adds and removals so they never interleave.
static RULES: std::sync::Mutex<u64> = std::sync::Mutex::new(0);

fn rule_epoch() -> u64 {
    *RULES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Removes TunRay's lookup rule unless a session added a newer one after `epoch`.
fn remove_rule_unless_newer(epoch: u64) {
    let g = RULES.lock().unwrap_or_else(|e| e.into_inner());
    if *g <= epoch {
        restore_dns();
    }
    drop(g);
}

/// The error that ends a start after the server refused the sign-in `n` times, or None to let OpenVPN try again.
fn refusal(n: u32, why: Option<&str>, signed_in: bool) -> Option<anyhow::Error> {
    use vpn_svc::proto::{OVPN_AUTH_REFUSED, OVPN_NEEDS_CODE, OVPN_REFUSED_WHY, OVPN_TURNED_AWAY};
    match why {
        Some(w) if w.starts_with("CRV1") => Some(anyhow::anyhow!("{OVPN_NEEDS_CODE}")),
        Some(w) => Some(anyhow::anyhow!("{OVPN_REFUSED_WHY}: {w}")),
        None if n < REFUSALS => None,
        None if signed_in => Some(anyhow::anyhow!("{OVPN_AUTH_REFUSED}")),
        // Without a sign-in this usually means the server is full or wants one it didn't ask for in the config.
        None => Some(anyhow::anyhow!("{OVPN_TURNED_AWAY}")),
    }
}

/// How many quiet or refused tries end the start: two rounds while they fit in READY_TIMEOUT, at least one. Each try
/// counts its first-reply time and the pause before the next.
fn quiet_limit(attempts: usize) -> usize {
    let fit = READY_TIMEOUT.as_secs() as usize / (openvpn::FIRST_REPLY_SECS + openvpn::RETRY_PAUSE_SECS) as usize;
    (attempts.max(1) * 2).min(fit).max(attempts.max(1))
}

/// The line that best explains a failed connect: the server's refusal with any reason it gave, else the last error.
/// A TLS line alone is no reason, since OpenVPN logs its progress with that word too.
fn last_reason<'a>(lines: impl DoubleEndedIterator<Item = &'a String> + Clone) -> Option<&'a String> {
    let mut rev = lines.clone().rev();
    rev.find(|l| l.contains("AUTH_FAILED"))
        // A pushed option OpenVPN skipped never explains a failure.
        .or_else(|| lines.clone().rev().filter(|l| !l.contains("[PUSH-OPTIONS]")).find(|l| l.contains("rror") || l.contains("failed") || l.contains("TLS Error") || l.contains("TLS handshake failed")))
        .or_else(|| lines.clone().rev().find(|l| !l.contains("[PUSH-OPTIONS]")))
}

fn powershell(script: &str) -> Option<std::process::Output> {
    let exe = std::env::var("SystemRoot").map(|r| format!("{r}\\System32\\WindowsPowerShell\\v1.0\\powershell.exe")).unwrap_or_else(|_| "powershell.exe".into());
    let mut cmd = std::process::Command::new(exe);
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output().ok()
}

/// block-outside-dns drops DNS on every other adapter, but Windows still asks another adapter's resolver first when
/// it ranks as high as TunRay's (another VPN's does), and waits about 12 s before trying the tunnel. A Name Resolution
/// Policy rule for every name sends lookups straight to the tunnel's resolver, as OpenVPN's own Windows service
/// does. Removed on stop, and on the service's next start after a crash.
fn send_dns_to_tunnel(dns: &[String]) -> u64 {
    let mut g = RULES.lock().unwrap_or_else(|e| e.into_inner());
    *g += 1;
    let epoch = *g;
    let servers: Vec<&String> = dns.iter().filter(|d| d.parse::<std::net::IpAddr>().is_ok()).collect();
    if servers.is_empty() {
        return epoch;
    }
    let list = servers.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(",");
    let script = format!(
        "Get-DnsClientNrptRule | Where-Object Comment -eq '{NRPT_COMMENT}' | Remove-DnsClientNrptRule -Force; Add-DnsClientNrptRule -Namespace '.' -NameServers {list} -Comment '{NRPT_COMMENT}'; Clear-DnsClientCache"
    );
    match powershell(&script) {
        Some(o) if o.status.success() => tracing::info!("lookups go to the tunnel's resolver"),
        Some(o) => tracing::warn!("couldn't send lookups to the tunnel's resolver: {}", String::from_utf8_lossy(&o.stderr).trim()),
        None => tracing::warn!("couldn't run PowerShell to set the tunnel's resolver"),
    }
    epoch
}

/// Only through `remove_rule_unless_newer`, which orders it after any add still running.
fn restore_dns() {
    let script = format!("$r = Get-DnsClientNrptRule | Where-Object Comment -eq '{NRPT_COMMENT}'; if ($r) {{ $r | Remove-DnsClientNrptRule -Force; Clear-DnsClientCache }}");
    let _ = powershell(&script);
}

/// Set on the fresh adapter before OpenVPN gives it an address, straight through IP Helper (netsh took about 2.5 s
/// here). The lowest metric makes it the first route and the first resolver Windows tries among normal adapters.
/// Duplicate address detection is off, as WireGuard does on its adapters: with it on, Windows held the new tunnel
/// address as tentative and every lookup failed for about 3 s after OpenVPN was ready. The adapter goes away on stop,
/// and with it both settings.
#[cfg(windows)]
fn prepare_adapter(luid: u64, metric: u32) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetIpInterfaceEntry, InitializeIpInterfaceEntry, MIB_IPINTERFACE_ROW, SetIpInterfaceEntry};
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    for family in [AF_INET, AF_INET6] {
        // SAFETY: the row is initialised by Windows, filled for this adapter's LUID, and only passed back to Windows.
        unsafe {
            let mut row: MIB_IPINTERFACE_ROW = std::mem::zeroed();
            InitializeIpInterfaceEntry(&mut row);
            row.Family = family;
            row.InterfaceLuid.Value = luid;
            if GetIpInterfaceEntry(&mut row) != 0 {
                continue;
            }
            row.UseAutomaticMetric = false;
            row.Metric = metric;
            row.DadTransmits = 0;
            if family == AF_INET {
                // Windows rejects an IPv4 row whose SitePrefixLength isn't 0.
                row.SitePrefixLength = 0;
            }
            let rc = SetIpInterfaceEntry(&mut row);
            if rc != 0 && family == AF_INET {
                tracing::warn!("couldn't set the VPN adapter's priority and address check: error {rc}");
            }
        }
    }
}

impl OvpnRun {
    /// The server's address as OpenVPN connected to it.
    pub fn remote_ip(&self) -> Option<String> {
        self.remote.lock().ok().and_then(|r| r.clone())
    }

    /// Whether this session was set to send all IPv4 traffic into its tunnel.
    pub fn redirects_ipv4(&self) -> bool {
        openvpn::redirects_ipv4(&self.runtime, self.pushed.lock().unwrap_or_else(|e| e.into_inner()).as_deref())
    }

    /// The network LUID of the session's adapter.
    pub fn luid(&self) -> Option<u64> {
        #[cfg(windows)]
        return self.adapter.as_ref().map(|a| a.luid);
        #[cfg(not(windows))]
        return netenv::adapters().ok()?.into_iter().find(|a| self.adapter.as_ref().is_some_and(|own| own.name == a.name)).map(|a| a.luid);
    }

    /// The session's own host routes, removed once OpenVPN has stopped.
    pub fn keep_host_routes(&mut self, routes: HostRoutes) {
        self.host_routes = Some(routes);
    }

    /// Stops through the management socket so OpenVPN removes its routes, or kills it if it doesn't answer.
    pub async fn stop(mut self) {
        let t0 = std::time::Instant::now();
        let graceful = !*self.exited.borrow() && self.ask_to_stop().await;
        let mut exited = self.exited.clone();
        // With `explicit-exit-notify n`, common in UDP configs, OpenVPN tells the server for n seconds before it exits.
        // A kill after GRACE costs nothing: closing the adapter drops OpenVPN's routes and the host route goes below.
        let done = graceful && tokio::time::timeout(GRACE, async { while !*exited.borrow() && exited.changed().await.is_ok() {} }).await.is_ok();
        if !done {
            if let Some(k) = self.kill.take() {
                let _ = k.send(());
            }
            let _ = tokio::time::timeout(Duration::from_secs(3), async { while !*exited.borrow() && exited.changed().await.is_ok() {} }).await;
            if let Some(ip) = self.remote.lock().ok().and_then(|r| r.clone()) {
                remove_host_route(&ip);
            }
        }
        // PowerShell takes about a second, so only when this session set the rule, and off the runtime's threads.
        if let Some(r) = self.dns_rule.take() {
            let _ = tokio::task::spawn_blocking(move || r.remove()).await;
        }
        self.adapter = None;
        #[cfg(not(windows))]
        drop(self.guard.take());
        drop(self.host_routes.take());
        for f in FILES {
            let _ = std::fs::remove_file(self.work.join(f));
        }
        tracing::info!("OpenVPN stopped in {} ms ({})", t0.elapsed().as_millis(), if done { "cleanly" } else { "killed" });
    }

    async fn ask_to_stop(&self) -> bool {
        let Ok(Ok(mut s)) = tokio::time::timeout(Duration::from_secs(1), tokio::net::TcpStream::connect(("127.0.0.1", self.mgmt.0))).await else { return false };
        let mut buf = [0u8; 256];
        let _ = tokio::time::timeout(Duration::from_millis(500), s.read(&mut buf)).await;
        let msg = format!("{}\nsignal SIGTERM\n", self.mgmt.1);
        s.write_all(msg.as_bytes()).await.is_ok()
    }
}

/// The distribution's own OpenVPN, which the Linux package depends on, or the one installed with the macOS app. Only a
/// program that nobody but root can change is run.
#[cfg(not(windows))]
pub fn stage(source_cores: &Path, _: &Path, _: impl Fn(&Path, &Path) -> Result<()>) -> Result<PathBuf> {
    let dirs = if cfg!(target_os = "macos") { vec![source_cores.join(openvpn::dir_name())] } else { vec!["/usr/sbin".into(), "/usr/bin".into()] };
    let dir = dirs.into_iter().find(|d| d.join(openvpn::PROGRAM).exists()).context("OpenVPN isn't installed. Install the openvpn package, then connect again")?;
    vpn_svc::secure::root_only(&dir.join(openvpn::PROGRAM))?;
    Ok(dir)
}

/// Where the OpenVPN files are staged and checked, like Xray's core.
#[cfg(windows)]
pub fn stage(source_cores: &Path, data: &Path, copy_if_changed: impl Fn(&Path, &Path) -> Result<()>) -> Result<PathBuf> {
    let src = source_cores.join(openvpn::dir_name());
    if !src.join(openvpn::PROGRAM).exists() {
        bail!("OpenVPN isn't installed with this copy of TunRay");
    }
    let dst = data.join("bin").join(openvpn::dir_name());
    std::fs::create_dir_all(&dst)?;
    for (file, want) in openvpn::FILES {
        copy_if_changed(&src.join(file), &dst.join(file))?;
        let got = vpn_core::xray::core::sha256_cached(&dst.join(file))?;
        if !got.eq_ignore_ascii_case(want) {
            bail!("{file} doesn't match the pinned OpenVPN {} build", openvpn::VERSION);
        }
    }
    Ok(dst)
}

#[cfg(test)]
mod reason_tests {
    #[test]
    fn an_unexplained_refusal_is_tried_again_first() {
        use super::{REFUSALS, refusal};
        use vpn_svc::proto as p;
        let said = |n, why, signed| refusal(n, why, signed).map(|e| e.to_string());
        assert_eq!((said(1, None, true), said(2, None, false)), (None, None));
        assert_eq!(said(REFUSALS, None, true).as_deref(), Some(p::OVPN_AUTH_REFUSED));
        assert_eq!(said(REFUSALS, None, false).as_deref(), Some(p::OVPN_TURNED_AWAY));
        assert_eq!(said(1, Some("Account expired"), true), Some(format!("{}: Account expired", p::OVPN_REFUSED_WHY)), "a reason is final");
        assert_eq!(said(1, Some("CRV1:R,E:abc:dXNlcg==:Enter the code"), true).as_deref(), Some(p::OVPN_NEEDS_CODE));
    }

    #[test]
    fn a_refusal_beats_tls_progress() {
        let t: Vec<String> =
            ["TLS: tls_multi_process: initial untrusted session promoted to trusted", "AUTH: Received control message: AUTH_FAILED,Account expired", "SIGTERM received"].map(String::from).to_vec();
        assert_eq!(super::last_reason(t.iter()).unwrap(), &t[1]);
        let t: Vec<String> = ["TCP connection failed", "TLS: tls_multi_process: initial untrusted session promoted to trusted"].map(String::from).to_vec();
        assert_eq!(super::last_reason(t.iter()).unwrap(), &t[0]);
        let t: Vec<String> = ["TLS Error: TLS handshake failed", "Options error: option 'tcp-nodelay' cannot be used in this context ([PUSH-OPTIONS])"].map(String::from).to_vec();
        assert_eq!(super::last_reason(t.iter()).unwrap(), &t[0]);
        let t: Vec<String> = ["UDPv4 link remote: [AF_INET]192.0.2.1:1194", "Options error: option 'tcp-nodelay' cannot be used in this context ([PUSH-OPTIONS])"].map(String::from).to_vec();
        assert_eq!(super::last_reason(t.iter()).unwrap(), &t[0]);
    }

    #[tokio::test]
    async fn waits_for_a_rule_removal_left_running() {
        super::note_removal(std::thread::spawn(|| std::thread::sleep(std::time::Duration::from_millis(300))));
        let t0 = std::time::Instant::now();
        assert!(super::rule_removed().await);
        assert!(t0.elapsed() >= std::time::Duration::from_millis(200));
        assert!(!super::rule_removed().await);
    }

    #[tokio::test]
    async fn the_address_that_answers_the_hello_is_found() {
        use tokio::io::AsyncWriteExt;
        let silent = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let answers = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = answers.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut s, _) = answers.accept().await.unwrap();
            // A framed server reset: length, then opcode 8 (P_CONTROL_HARD_RESET_SERVER_V2) in the top five bits.
            s.write_all(&[0, 1, 8 << 3]).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        });
        let config = format!("client\nproto tcp\nremote 127.0.0.1 {}\nremote 127.0.0.1 {port}\n", silent.local_addr().unwrap().port());
        assert_eq!(super::first_to_answer(&config, std::time::Duration::from_millis(1500)).await, Some(1));
        assert_eq!(super::first_to_answer("client\nremote 127.0.0.1 1\n", std::time::Duration::from_millis(100)).await, None, "one address");
    }

    #[test]
    fn quiet_servers_get_a_second_try_while_it_fits() {
        assert_eq!(super::quiet_limit(1), 2);
        assert_eq!(super::quiet_limit(2), 3);
        assert_eq!(super::quiet_limit(3), 3);
        assert_eq!(super::quiet_limit(4), 4);
    }
}
