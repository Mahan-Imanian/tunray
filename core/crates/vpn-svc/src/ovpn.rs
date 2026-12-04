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

const READY_TIMEOUT: Duration = Duration::from_secs(30);
const CONFIG: &str = "openvpn.ovpn";
const MGMT: &str = "management.txt";
const AUTH: &str = "auth.txt";
/// The server's address while connected, so a crash can still remove the host route OpenVPN added.
const REMOTE: &str = "remote.txt";

/// TunRay's adapter, held open for the whole session; closing it removes the adapter.
struct Adapter {
    handle: usize,
    close: unsafe extern "system" fn(*mut core::ffi::c_void),
    /// The adapter's network LUID, for setting its interface options directly.
    luid: u64,
}

impl Drop for Adapter {
    fn drop(&mut self) {
        // SAFETY: the handle came from WintunCreateAdapter in the same library and is closed exactly once.
        unsafe { (self.close)(self.handle as *mut core::ffi::c_void) }
    }
}

#[cfg(windows)]
fn create_adapter(wintun: &Path, name: &str) -> Result<Adapter> {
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
fn create_adapter(_wintun: &Path, _name: &str) -> Result<Adapter> {
    bail!("OpenVPN in VPN mode needs Windows")
}

pub struct OvpnRun {
    pub events: broadcast::Sender<CoreEvent>,
    adapter: Option<Adapter>,
    kill: Option<oneshot::Sender<()>>,
    exited: watch::Receiver<bool>,
    mgmt: (u16, String),
    work: PathBuf,
    remote: Arc<Mutex<Option<String>>>,
    /// Set the lookup rule, so stop has to remove it.
    own_dns: bool,
}

fn random_secret() -> String {
    vpn_core::xray::config::Credentials::random().pass
}

/// Removes the host route OpenVPN adds towards its server, when OpenVPN couldn't remove it itself.
fn remove_host_route(ip: &str) {
    if ip.parse::<std::net::Ipv4Addr>().is_err() {
        return;
    }
    let mut cmd = std::process::Command::new(std::env::var("SystemRoot").map(|r| format!("{r}\\System32\\route.exe")).unwrap_or_else(|_| "route.exe".into()));
    cmd.args(["delete", ip, "mask", "255.255.255.255"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.output();
}

/// Cleans up after a service crash that left OpenVPN's files or host route behind.
pub fn recover(work: &Path) {
    if let Ok(ip) = std::fs::read_to_string(work.join(REMOTE)) {
        remove_host_route(ip.trim());
        // A session that ended this way may also have left its lookup rule.
        restore_dns();
        tracing::warn!("removed the host route and lookup rule an earlier OpenVPN session left");
    }
    for f in [CONFIG, MGMT, AUTH, REMOTE] {
        let _ = std::fs::remove_file(work.join(f));
    }
}

/// `fronted`: Xray's TUN will sit in front, so OpenVPN gets its own adapter and leaves routes and lookups to Xray.
pub async fn start(bin_dir: &Path, wintun: &Path, work: &Path, clean: &str, auth: Option<(String, String)>, dns: &[String], fronted: bool) -> Result<OvpnRun> {
    std::fs::create_dir_all(work)?;
    // The lookup rule goes in while OpenVPN connects (PowerShell takes about a second, and Windows a moment more to
    // apply it), so lookups work as soon as the tunnel is up. Until then 1.1.1.1 answers over the normal route.
    let dns_rule = (!fronted).then(|| {
        let dns = dns.to_vec();
        std::thread::spawn(move || send_dns_to_tunnel(&dns))
    });
    let name = if fronted { netenv::OVPN_ADAPTER } else { netenv::OWN_ADAPTER };
    let adapter = create_adapter(wintun, name)?;
    prepare_adapter(adapter.luid, if fronted { 50 } else { 1 });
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
    std::fs::write(work.join(CONFIG), text)?;

    let mut cmd = tokio::process::Command::new(bin_dir.join("openvpn.exe"));
    // OpenSSL looks for legacy.dll (BF-CBC and other old ciphers) in a fixed build path unless told otherwise.
    cmd.env("OPENSSL_MODULES", bin_dir);
    cmd.arg("--config").arg(work.join(CONFIG)).current_dir(work).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let mut child = cmd.spawn().context("OpenVPN couldn't be started")?;
    contain(&child);

    let (events, _) = broadcast::channel(512);
    let (state_tx, mut state_rx) = tokio::sync::mpsc::unbounded_channel::<LineState>();
    let remote = Arc::new(Mutex::new(None::<String>));
    let tail = Arc::new(Mutex::new(Vec::<String>::new()));
    for reader in [child.stdout.take().map(|r| Box::new(r) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|r| Box::new(r) as _)].into_iter().flatten() {
        let (events, state_tx, remote, tail, work) = (events.clone(), state_tx.clone(), remote.clone(), tail.clone(), work.to_path_buf());
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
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
                if let Some(reply) = l.split("PUSH_REPLY,").nth(1) {
                    let routing: Vec<&str> = reply
                        .trim_end_matches(['\'', ' '])
                        .split(',')
                        .filter(|o| o.starts_with("route") || o.starts_with("redirect") || o.starts_with("dhcp-option DNS") || o.starts_with("ifconfig") || o.starts_with("block"))
                        .collect();
                    tracing::info!("openvpn pushed: {}", routing.join(", "));
                }
                let _ = events.send(CoreEvent::Log(format!("[openvpn] {l}")));
            }
        });
    }
    drop(state_tx);

    // One task owns the child: it reports the exit, or kills OpenVPN when asked.
    let (kill_tx, kill_rx) = oneshot::channel::<()>();
    let (exit_tx, exited) = watch::channel(false);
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
    let run = OvpnRun { events, adapter: Some(adapter), kill: Some(kill_tx), exited, mgmt: (port, pass), work: work.to_path_buf(), remote, own_dns: !fronted };
    let outcome = tokio::time::timeout(READY_TIMEOUT, async {
        let mut exited = run.exited.clone();
        loop {
            tokio::select! {
                s = state_rx.recv() => match s {
                    Some(LineState::Ready) => return Ok(()),
                    Some(LineState::AuthFailed) if signed_in => bail!("{}", vpn_svc::proto::OVPN_AUTH_REFUSED),
                    // Without a sign-in this usually means the server is full or wants one it didn't ask for in the config.
                    Some(LineState::AuthFailed) => bail!("{}", vpn_svc::proto::OVPN_TURNED_AWAY),
                    Some(LineState::Fatal(why)) => bail!("OpenVPN stopped: {why}"),
                    Some(LineState::Remote(_)) => {}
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
        Err(_) => Some(anyhow::anyhow!("OpenVPN didn't finish connecting to the server within {} seconds", READY_TIMEOUT.as_secs())),
    };
    if let Some(e) = failure {
        let last = tail.lock().ok().and_then(|t| t.iter().rev().find(|l| l.contains("rror") || l.contains("TLS") || l.contains("failed")).or(t.last()).cloned());
        run.stop().await;
        return Err(match last {
            Some(l) => anyhow::anyhow!("{e:#} (OpenVPN's last line: {})", l.trim()),
            None => e,
        });
    }
    if let Some(t) = dns_rule {
        let _ = t.join();
    }
    // The sign-in file is only read at connect and renegotiation, so it stays in the protected folder until stop.
    Ok(run)
}

const NRPT_COMMENT: &str = "TunRay VPN mode";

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
fn send_dns_to_tunnel(dns: &[String]) {
    let servers: Vec<&String> = dns.iter().filter(|d| d.parse::<std::net::IpAddr>().is_ok()).collect();
    if servers.is_empty() {
        return;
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
}

pub fn restore_dns() {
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

#[cfg(not(windows))]
fn prepare_adapter(_luid: u64, _metric: u32) {}

impl OvpnRun {
    /// The server's address as OpenVPN connected to it.
    pub fn remote_ip(&self) -> Option<String> {
        self.remote.lock().ok().and_then(|r| r.clone())
    }

    /// Stops through the management socket so OpenVPN removes its routes, or kills it if it doesn't answer.
    pub async fn stop(mut self) {
        let graceful = !*self.exited.borrow() && self.ask_to_stop().await;
        let mut exited = self.exited.clone();
        let done = graceful && tokio::time::timeout(Duration::from_secs(4), async { while !*exited.borrow() && exited.changed().await.is_ok() {} }).await.is_ok();
        if !done {
            if let Some(k) = self.kill.take() {
                let _ = k.send(());
            }
            let _ = tokio::time::timeout(Duration::from_secs(3), async { while !*exited.borrow() && exited.changed().await.is_ok() {} }).await;
            if let Some(ip) = self.remote.lock().ok().and_then(|r| r.clone()) {
                remove_host_route(&ip);
            }
        }
        // PowerShell takes about a second, so only when this session set the rule.
        if self.own_dns {
            restore_dns();
        }
        drop(self.adapter.take());
        for f in [CONFIG, MGMT, AUTH, REMOTE] {
            let _ = std::fs::remove_file(self.work.join(f));
        }
    }

    async fn ask_to_stop(&self) -> bool {
        let Ok(Ok(mut s)) = tokio::time::timeout(Duration::from_secs(1), tokio::net::TcpStream::connect(("127.0.0.1", self.mgmt.0))).await else { return false };
        let mut buf = [0u8; 256];
        let _ = tokio::time::timeout(Duration::from_millis(500), s.read(&mut buf)).await;
        let msg = format!("{}\nsignal SIGTERM\n", self.mgmt.1);
        s.write_all(msg.as_bytes()).await.is_ok()
    }
}

/// Where the OpenVPN files are staged and checked, like Xray's core.
pub fn stage(source_cores: &Path, data: &Path, copy_if_changed: impl Fn(&Path, &Path) -> Result<()>) -> Result<PathBuf> {
    let src = source_cores.join(openvpn::dir_name());
    if !src.join("openvpn.exe").exists() {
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
