// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

use super::api;

/// Starts a child that the system ends when this program does, even after a crash. Linux ties that to the thread that
/// started the child, so one thread that never ends starts them all.
#[cfg(target_os = "linux")]
fn spawn_tied(mut cmd: Command) -> std::io::Result<Child> {
    type Job = Box<dyn FnOnce() + Send>;
    static STARTER: std::sync::OnceLock<std::sync::mpsc::Sender<Job>> = std::sync::OnceLock::new();
    let starter = STARTER.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        std::thread::spawn(move || rx.into_iter().for_each(|job| job()));
        tx
    });
    // SAFETY: prctl is async-signal-safe and only sets a flag of the new process.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let rt = tokio::runtime::Handle::current();
    let (tx, rx) = std::sync::mpsc::channel();
    let job: Job = Box::new(move || {
        let _rt = rt.enter();
        let _ = tx.send(cmd.spawn());
    });
    starter.send(job).map_err(|_| std::io::Error::other("the starter thread is gone"))?;
    rx.recv().map_err(std::io::Error::other)?
}

#[cfg(not(target_os = "linux"))]
fn spawn_tied(mut cmd: Command) -> std::io::Result<Child> {
    cmd.spawn()
}

pub fn hide_window(cmd: &mut Command) {
    // DETACHED_PROCESS: no console at all. CREATE_NO_WINDOW still starts a hidden conhost.exe.
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0000_0008);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoreEvent {
    Started { pid: u32 },
    Log(String),
    Exited { code: Option<i32>, restarting: bool, attempt: u32 },
    GaveUp { reason: String },
}

/// Every Xray child joins a kill-on-close Job Object, so Xray can't outlive the engine even after a force-kill.
#[cfg(windows)]
mod job {
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::*;

    static JOB: OnceLock<usize> = OnceLock::new();

    fn handle() -> HANDLE {
        *JOB.get_or_init(|| unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return 0;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(h, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32);
            h as usize
        }) as HANDLE
    }

    pub fn adopt(child: &tokio::process::Child) -> bool {
        let job = handle();
        match child.raw_handle() {
            Some(h) if !job.is_null() => unsafe { AssignProcessToJobObject(job, h as HANDLE) != 0 },
            _ => false,
        }
    }
}

/// Puts a child into the job that closes with this process, so it can't outlive a crash.
pub fn contain(child: &tokio::process::Child) -> bool {
    #[cfg(windows)]
    return job::adopt(child);
    #[cfg(not(windows))]
    {
        let _ = child;
        false
    }
}

/// Xray waits for its config on stdin and does nothing until it arrives.
fn start_waiting(bin: &std::path::Path) -> Result<Child> {
    #[cfg_attr(not(target_os = "android"), allow(unused_mut))]
    let mut cmd = Command::new(bin);
    #[cfg(target_os = "android")]
    // SAFETY: keep_files only calls fcntl, which is async-signal-safe.
    unsafe {
        cmd.pre_exec(|| {
            keep_files();
            Ok(())
        });
    }
    start_with(bin, cmd)
}

/// Keeps the app's open files out of a new process. Android 9 hands out the VPN interface without close-on-exec.
#[cfg(target_os = "android")]
fn keep_files() {
    for fd in 3..4096 {
        // SAFETY: an unused number only makes fcntl fail.
        unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) };
    }
}

/// An Xray that inherits the interface VpnService opened. Only the live core gets it: any other process left holding a
/// copy would keep the phone's VPN on after a disconnect.
#[cfg(target_os = "android")]
fn start_with_tun(bin: &std::path::Path) -> Result<Child> {
    let tun = crate::android::tun().context("the VPN interface is closed")?;
    let mut cmd = Command::new(bin);
    cmd.env("XRAY_TUN_FD", tun.fd.to_string());
    // SAFETY: fcntl is async-signal-safe, and the flag changes only in the new process.
    unsafe {
        cmd.pre_exec(move || {
            keep_files();
            if libc::fcntl(tun.fd, libc::F_SETFD, 0) == -1 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
        });
    }
    start_with(bin, cmd)
}

fn start_with(bin: &std::path::Path, mut cmd: Command) -> Result<Child> {
    cmd.args(["run", "-config", "stdin:"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let child = spawn_tied(cmd).with_context(|| format!("starting {}", bin.display()))?;
    #[cfg(windows)]
    if !job::adopt(&child) {
        tracing::warn!("could not tie Xray to the engine's job object");
    }
    Ok(child)
}

/// Xray processes already started and waiting for a config. From an engine without a console, as the installed one
/// runs, Windows takes ~250 ms to create each process. Keeping two ready moves that wait off connects, switches and tests.
static SPARES: std::sync::Mutex<Vec<Spare>> = std::sync::Mutex::new(Vec::new());
/// A process's pipes work only in the runtime that started it.
struct Spare {
    bin: PathBuf,
    runtime: tokio::runtime::Id,
    child: Child,
}

/// A phone starts a process much faster, and each one waiting takes about 30 MB there.
const SPARES_WANTED: usize = if cfg!(target_os = "android") { 0 } else { 2 };

fn take_spare(bin: &std::path::Path) -> Option<Child> {
    let mut spares = SPARES.lock().unwrap_or_else(|e| e.into_inner());
    let runtime = tokio::runtime::Handle::current().id();
    // A spare that exited, or one for another Xray version, is no use.
    spares.retain_mut(|s| s.bin == bin && matches!(s.child.try_wait(), Ok(None)));
    let i = spares.iter().rposition(|s| s.runtime == runtime)?;
    Some(spares.swap_remove(i).child)
}

/// Tops the spares back up in the background.
pub fn prewarm(bin: &std::path::Path) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
    let bin = bin.to_path_buf();
    let runtime = handle.id();
    handle.clone().spawn_blocking(move || {
        let _rt = handle.enter();
        loop {
            let have = SPARES.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|s| s.bin == bin && s.runtime == runtime).count();
            if have >= SPARES_WANTED {
                return;
            }
            match start_waiting(&bin) {
                Ok(c) => SPARES.lock().unwrap_or_else(|e| e.into_inner()).push(Spare { bin: bin.clone(), runtime, child: c }),
                Err(_) => return,
            }
        }
    });
}

pub async fn spawn(bin: &std::path::Path, config: &serde_json::Value) -> Result<Child> {
    #[cfg(target_os = "android")]
    let special = super::config::has_tun(config).then(|| start_with_tun(bin)).transpose()?;
    #[cfg(not(target_os = "android"))]
    let special = None;
    let mut child = match special.or_else(|| take_spare(bin)) {
        Some(c) => c,
        None => start_waiting(bin)?,
    };
    prewarm(bin);
    let mut stdin = child.stdin.take().context("no stdin")?;
    stdin.write_all(&serde_json::to_vec(config)?).await?;
    drop(stdin);
    Ok(child)
}

pub async fn wait_port(port: u16, timeout: Duration) -> Result<()> {
    port_open(port, timeout, None, || None, || false, || None).await
}

/// Like `wait_port`, but returns as soon as Xray exits instead of waiting out the timeout. The port counts as open
/// only once Xray itself listens on it: the port was free when it was picked, but another app can take it before
/// Xray binds it, and would then answer in Xray's place while Xray fails. When Windows can't say who listens, the
/// port doesn't count as Xray's. Only this port is checked. Xray can still exit just after it opens, when another of
/// its ports is taken, and the supervisor then sees the exit.
pub async fn wait_port_or_exit(child: &mut Child, port: u16, timeout: Duration) -> Result<()> {
    let pid = child.id();
    port_open(port, timeout, pid, || child.try_wait().ok().flatten().map(|s| s.to_string()), || false, || listening_pids(port)).await
}

/// Xray 26.11.9 starts its inbounds one at a time in random order (Go map order). When the TUN goes first, no later
/// inbound listens until its adapter is made and set up. Wintun can take longer than the normal limit to create the
/// adapter, and when Windows hasn't readied it yet Xray retries the setup once a second, up to 15 times. Once Wintun
/// has said it's creating the adapter, or Xray has reported a retry, the wait goes on for at most this long past the
/// normal limit. If the retries run out, Xray exits and says why.
const TUN_SETUP_LIMIT: Duration = Duration::from_secs(16);

/// The processes listening on a local IPv4 TCP port, or None when Windows can't say.
#[cfg(windows)]
fn listening_pids(port: u16) -> Option<Vec<u32>> {
    use windows_sys::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
    use windows_sys::Win32::NetworkManagement::IpHelper::{GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER};
    use windows_sys::Win32::Networking::WinSock::AF_INET;
    let mut size: u32 = 16 * 1024;
    for _ in 0..5 {
        let mut buf = vec![0u32; (size as usize).div_ceil(4)];
        // SAFETY: `buf` is u32-aligned and `size` bytes long, and the call writes no more than `size` bytes.
        let rc = unsafe { GetExtendedTcpTable(buf.as_mut_ptr().cast(), &mut size, 0, AF_INET as u32, TCP_TABLE_OWNER_PID_LISTENER, 0) };
        if rc == ERROR_INSUFFICIENT_BUFFER {
            size += 16 * 1024;
            continue;
        }
        if rc != 0 {
            return None;
        }
        let words = std::mem::size_of::<MIB_TCPROW_OWNER_PID>() / 4;
        let count = (buf[0] as usize).min((buf.len() - 1) / words);
        // Each row: state, local address, local port (network order), remote address, remote port, owner PID.
        return Some((0..count).map(|i| &buf[1 + i * words..1 + (i + 1) * words]).filter(|w| u16::from_be(w[2] as u16) == port).map(|w| w[5]).collect());
    }
    None
}

/// 0 stands for a listener whose process belongs to another user, which Linux doesn't name.
#[cfg(target_os = "linux")]
fn listening_pids(port: u16) -> Option<Vec<u32>> {
    let mut inodes = listeners(&std::fs::read_to_string("/proc/net/tcp").ok()?, port);
    // A listener on every address, IPv6 included, is only in the second table.
    inodes.extend(listeners(&std::fs::read_to_string("/proc/net/tcp6").unwrap_or_default(), port));
    if inodes.is_empty() {
        return Some(Vec::new());
    }
    let links: Vec<String> = inodes.iter().map(|i| format!("socket:[{i}]")).collect();
    let mut pids = Vec::new();
    for p in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(pid) = p.file_name().to_string_lossy().parse::<u32>() else { continue };
        let fds = std::fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten();
        if fds.filter_map(|f| std::fs::read_link(f.path()).ok()).any(|l| links.iter().any(|i| l.as_os_str() == i.as_str())) {
            pids.push(pid);
        }
    }
    Some(if pids.is_empty() { vec![0] } else { pids })
}

/// The socket inodes listening on a port, from `/proc/net/tcp`.
#[cfg(any(target_os = "linux", test))]
fn listeners(table: &str, port: u16) -> Vec<String> {
    let at = format!(":{port:04X}");
    table.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).filter(|f| f.len() > 9 && f[3] == "0A" && f[1].ends_with(&at)).map(|f| f[9].to_string()).collect()
}

#[cfg(target_os = "macos")]
fn listening_pids(port: u16) -> Option<Vec<u32>> {
    Some(crate::macproc::listening_pids(port))
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn listening_pids(_port: u16) -> Option<Vec<u32>> {
    None
}

/// Who answers on a port that accepted a connection.
#[derive(Debug, Clone, PartialEq)]
enum Owner {
    Xray,
    /// Another process listens there. Xray's own bind error usually ends the wait soon after.
    Other(Vec<u32>),
    /// Windows couldn't list the listeners, or listed none for a port that just answered.
    Unknown,
}

fn owner_of(listeners: Option<Vec<u32>>, xray: u32) -> Owner {
    match listeners {
        Some(pids) if pids.contains(&xray) => Owner::Xray,
        Some(pids) if !pids.is_empty() => Owner::Other(pids),
        _ => Owner::Unknown,
    }
}

/// How often the listener table is read while the port answers but isn't confirmed as Xray's.
const OWNER_RECHECK: Duration = Duration::from_millis(50);

async fn port_open(
    port: u16,
    timeout: Duration,
    xray_pid: Option<u32>,
    mut exited: impl FnMut() -> Option<String>,
    mut setting_up_tun: impl FnMut() -> bool,
    mut listeners: impl FnMut() -> Option<Vec<u32>>,
) -> Result<()> {
    // On Windows a connect to a local port that isn't open yet hangs for ~500 ms instead of failing. So a new try
    // starts every 2 ms while the earlier ones wait, and the first one made after Xray listens connects at once.
    let start = Instant::now();
    let mut tries = futures::stream::FuturesUnordered::new();
    let mut tick = tokio::time::interval(Duration::from_millis(2));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut last_owner: Option<(Instant, Owner)> = None;
    loop {
        tokio::select! {
            Some(open) = futures::StreamExt::next(&mut tries), if !tries.is_empty() => {
                let open: bool = open;
                if !open {
                    continue;
                }
                // Android doesn't say who listens.
                let Some(pid) = xray_pid.filter(|_| cfg!(any(windows, target_os = "linux", target_os = "macos"))) else { return Ok(()) };
                if last_owner.as_ref().is_some_and(|(at, _)| at.elapsed() < OWNER_RECHECK) {
                    continue;
                }
                let owner = owner_of(listeners(), pid);
                if owner == Owner::Xray {
                    return Ok(());
                }
                last_owner = Some((Instant::now(), owner));
            }
            _ = tick.tick() => {
                if let Some(status) = exited() {
                    bail!("Xray stopped while starting ({status})");
                }
                let waited = start.elapsed();
                if waited >= timeout && (waited >= timeout + TUN_SETUP_LIMIT || !setting_up_tun()) {
                    let ms = waited.as_millis().min((timeout + TUN_SETUP_LIMIT).as_millis()) / 1000 * 1000;
                    match last_owner.map(|(_, o)| o) {
                        Some(Owner::Other(pids)) => bail!("Xray did not open port {port} within {ms} ms, because another app (process {}) listens on it", pids.iter().map(u32::to_string).collect::<Vec<_>>().join(", ")),
                        Some(Owner::Unknown) => bail!("Xray did not open port {port} within {ms} ms that TunRay could confirm: the port answered, but Windows didn't say which app listens on it"),
                        _ => bail!("Xray did not open port {port} within {ms} ms"),
                    }
                }
                tries.push(async move { matches!(tokio::time::timeout(Duration::from_millis(25), tokio::net::TcpStream::connect(("127.0.0.1", port))).await, Ok(Ok(_))) });
            }
        }
    }
}

/// A short-lived local proxy that leaves through one adapter, for downloads that should bypass another VPN. Stops on drop.
pub struct BoundProxy {
    _child: Child,
    pub url: String,
}

pub async fn bound_proxy(bin: &std::path::Path, iface: &str) -> Result<BoundProxy> {
    let port = free_ports(1)?[0];
    let creds = crate::xray::config::Credentials::random();
    let config = serde_json::json!({
        "log": { "loglevel": "none" },
        "inbounds": [{ "listen": "127.0.0.1", "port": port, "protocol": "socks", "settings": { "auth": "password", "accounts": [{ "user": creds.user, "pass": creds.pass }], "udp": false } }],
        "outbounds": [{ "protocol": "freedom", "streamSettings": { "sockopt": { "interface": iface } } }],
    });
    let mut child = spawn(bin, &config).await?;
    wait_port_or_exit(&mut child, port, Duration::from_secs(5)).await?;
    Ok(BoundProxy { _child: child, url: format!("socks5h://{}:{}@127.0.0.1:{port}", creds.user, creds.pass) })
}

/// A free port that isn't one of `taken`. Windows often hands a port that was just released straight back,
/// so a second `free_ports` call can repeat one from the first.
pub fn free_port_except(taken: &[u16]) -> Option<u16> {
    (0..32).filter_map(|_| free_ports(1).ok()?.first().copied()).find(|p| *p != 0 && !taken.contains(p))
}

pub fn free_ports(n: usize) -> Result<Vec<u16>> {
    /// Ports given out lately. An engine needs a moment to open its own, and another one starting meanwhile must not
    /// get the same.
    static GIVEN: std::sync::Mutex<Option<std::collections::HashMap<u16, Instant>>> = std::sync::Mutex::new(None);
    const KEPT: Duration = Duration::from_secs(20);
    let mut given = GIVEN.lock().unwrap_or_else(|e| e.into_inner());
    let given = given.get_or_insert_default();
    given.retain(|_, at| at.elapsed() < KEPT);
    // All are held until the end, so Windows offers a new port each time.
    let (mut held, mut ports, mut recent) = (Vec::new(), Vec::new(), Vec::new());
    while ports.len() < n {
        let l = match std::net::TcpListener::bind("127.0.0.1:0") {
            Ok(l) => l,
            Err(e) => match recent.pop() {
                Some(p) => {
                    ports.push(p);
                    continue;
                }
                None => return Err(e.into()),
            },
        };
        let port = l.local_addr()?.port();
        held.push(l);
        if given.contains_key(&port) && recent.len() < 2048 { recent.push(port) } else { ports.push(port) }
    }
    given.extend(ports.iter().map(|p| (*p, Instant::now())));
    Ok(ports)
}

/// Xray's errors from while it starts, so a failed start can say why. Its access log and warnings can name the sites
/// people visit, so those are never kept. Xray logs to stdout. Only Wintun and a crashing Go runtime write to
/// stderr, and Wintun's lines are all problems, such as "Failed to take device installation mutex".
#[derive(Default)]
struct StartLog {
    lines: std::collections::VecDeque<String>,
    tun_retry: bool,
    /// Wintun said it's creating the adapter.
    creating_adapter: bool,
}

impl StartLog {
    const KEEP: usize = 3;

    fn note(&mut self, line: &str, stderr: bool) {
        // A Go crash prints "panic: ..." and then a stack, which would push the reason out.
        if line.starts_with(['\t', ' ']) || line.starts_with("goroutine ") {
            return;
        }
        let line = line.trim();
        if line.contains("Interface configuration failed, retrying") {
            self.tun_retry = true;
        }
        if line.contains("Creating adapter") {
            self.creating_adapter = true;
        }
        // Xray opens an adapter of that name first and creates one when there's none, so this miss is the normal
        // way to a new adapter, not a problem.
        if line.contains("Failed to find matching adapter name") {
            return;
        }
        let problem = (stderr && !line.is_empty()) || ["[Error]", "Failed to start", "panic:"].iter().any(|m| line.contains(m));
        if !problem || line.contains(" accepted ") || line.contains("core: Xray ") {
            return;
        }
        if self.lines.len() == Self::KEEP {
            self.lines.pop_front();
        }
        self.lines.push_back(line.to_string());
    }

    /// Where the TUN's setup was, when it was still going on.
    fn tun_step(&self) -> Option<&'static str> {
        if self.tun_retry {
            Some("Xray was still retrying its settings")
        } else if self.creating_adapter {
            Some("Wintun was still creating it")
        } else {
            None
        }
    }

    /// The kept lines without their timestamps, on one line.
    fn said(&self) -> Option<String> {
        let strip = |l: &str| -> String {
            let b = l.as_bytes();
            let stamped = b.len() > 27 && b[4] == b'/' && b[7] == b'/' && b[10] == b' ' && b[13] == b':';
            let rest = if stamped { l.split_once(' ').and_then(|(_, r)| r.split_once(' ')).map_or(l, |(_, r)| r) } else { l };
            rest.chars().take(300).collect()
        };
        (!self.lines.is_empty()).then(|| self.lines.iter().map(|l| strip(l)).collect::<Vec<_>>().join(" | "))
    }
}

type SharedStartLog = std::sync::Arc<std::sync::Mutex<StartLog>>;

fn pipe_logs(child: &mut Child, tx: broadcast::Sender<CoreEvent>, start: Option<SharedStartLog>) -> Vec<tokio::task::JoinHandle<()>> {
    let mut readers = Vec::new();
    for (reader, stderr) in [
        (child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), false),
        (child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), true),
    ]
    .into_iter()
    .filter_map(|(r, e)| r.map(|r| (r, e)))
    {
        let tx = tx.clone();
        let start = start.clone();
        readers.push(tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                if let Some(log) = &start {
                    log.lock().unwrap_or_else(|e| e.into_inner()).note(&l, stderr);
                }
                let _ = tx.send(CoreEvent::Log(l));
            }
        }));
    }
    readers
}

/// Waits until Xray owns `port`, as `port_open` judges it. On failure Xray is killed and the error carries what it
/// printed while starting.
async fn ready_or_kill(child: &mut Child, port: u16, log: &SharedStartLog, readers: Vec<tokio::task::JoinHandle<()>>) -> Result<()> {
    let checked = {
        let log = log.clone();
        // A retry can take longer than Xray's 1 s pause when the routes are slow to set, so any retry counts.
        let setting_up_tun = move || {
            let log = log.lock().unwrap_or_else(|e| e.into_inner());
            log.tun_retry || log.creating_adapter
        };
        let pid = child.id();
        port_open(port, Duration::from_secs(8), pid, || child.try_wait().ok().flatten().map(|s| s.to_string()), setting_up_tun, || listening_pids(port)).await
    };
    let Err(e) = checked else { return Ok(()) };
    let _ = child.kill().await;
    // Xray's pipes close once it has exited, so the readers end with its last lines read.
    let _ = tokio::time::timeout(Duration::from_secs(1), futures::future::join_all(readers)).await;
    let log = log.lock().unwrap_or_else(|e| e.into_inner());
    let e = match log.tun_step() {
        Some(step) if format!("{e:#}").contains("did not open port") => anyhow::anyhow!("{e:#}, because its VPN adapter did not come up: {step}"),
        _ => e,
    };
    Err(match log.said() {
        Some(said) => anyhow::anyhow!("{e:#}. Xray said: {said}"),
        None => e,
    })
}

pub struct Supervisor {
    pub events: broadcast::Sender<CoreEvent>,
    pub running: watch::Receiver<bool>,
    pub pid: watch::Receiver<u32>,
    cancel: CancellationToken,
    task: tokio::task::JoinHandle<()>,
    /// A supervisor dropped without `stop` (a connect cancelled partway) still ends its Xray.
    _ends_on_drop: tokio_util::sync::DropGuard,
    bin: PathBuf,
    live: std::sync::Arc<Live>,
}

pub struct SupervisorOptions {
    pub max_restarts: u32,
    pub window: Duration,
    pub ready_port: Option<u16>,
}

impl Default for SupervisorOptions {
    fn default() -> Self {
        Self { max_restarts: 5, window: Duration::from_secs(60), ready_port: None }
    }
}

impl Supervisor {
    pub async fn start(bin: PathBuf, config: serde_json::Value, opts: SupervisorOptions) -> Result<Self> {
        let (events, _) = broadcast::channel(512);
        let (run_tx, running) = watch::channel(false);
        let (pid_tx, pid) = watch::channel(0u32);
        let cancel = CancellationToken::new();

        let mut child = spawn(&bin, &config).await?;
        // Nobody listens on `events` until start returns, so what Xray prints meanwhile is kept here as well.
        let start_log = SharedStartLog::default();
        let readers = pipe_logs(&mut child, events.clone(), Some(start_log.clone()));
        if let Some(p) = opts.ready_port {
            ready_or_kill(&mut child, p, &start_log, readers).await?;
        }
        let _ = events.send(CoreEvent::Started { pid: child.id().unwrap_or(0) });
        let _ = pid_tx.send(child.id().unwrap_or(0));
        let _ = run_tx.send(true);

        let ev = events.clone();
        let c = cancel.clone();
        let live = std::sync::Arc::new(Live::new(config));
        let current = live.clone();
        let task_bin = bin.clone();
        let task = tokio::spawn(async move {
            let bin = task_bin;
            let mut child = child;
            let mut recent: Vec<Instant> = Vec::new();
            loop {
                let mut code = tokio::select! {
                    _ = c.cancelled() => {
                        let _ = child.kill().await;
                        let _ = run_tx.send(false);
                        return;
                    }
                    status = child.wait() => status.ok().and_then(|s| s.code()),
                };
                let _ = run_tx.send(false);
                // Only a core that ran counts against the window. A run of failed restarts never ages out of it,
                // so it always ends in GaveUp.
                recent.retain(|t| t.elapsed() < opts.window);
                let mut last_error: Option<String> = None;
                loop {
                    recent.push(Instant::now());
                    let attempt = recent.len() as u32;
                    if attempt > opts.max_restarts {
                        let _ = ev.send(CoreEvent::Exited { code, restarting: false, attempt });
                        let mut reason = format!("Xray stopped {attempt} times in {} s", opts.window.as_secs());
                        if let Some(e) = &last_error {
                            reason.push_str(&format!(". The last restart failed: {e}"));
                        }
                        let _ = ev.send(CoreEvent::GaveUp { reason });
                        return;
                    }
                    let _ = ev.send(CoreEvent::Exited { code, restarting: true, attempt });
                    let backoff = Duration::from_millis(200 * 2u64.pow(attempt.saturating_sub(1).min(5)));
                    tokio::select! { _ = c.cancelled() => return, _ = tokio::time::sleep(backoff) => {} }
                    let config = current.restart();
                    // The local ports can have changed since the first start.
                    let ready_port = opts.ready_port.map(|p| socks_port(&config).unwrap_or(p));
                    let mut next = match spawn(&bin, &config).await {
                        Ok(next) => next,
                        Err(e) => {
                            let _ = ev.send(CoreEvent::GaveUp { reason: format!("could not restart Xray: {e:#}") });
                            return;
                        }
                    };
                    let log = SharedStartLog::default();
                    let readers = pipe_logs(&mut next, ev.clone(), Some(log.clone()));
                    // A restart is judged the way the first start was. Started goes out only once Xray owns its port.
                    if let Some(p) = ready_port {
                        let checked = tokio::select! {
                            _ = c.cancelled() => {
                                let _ = next.kill().await;
                                return;
                            }
                            r = ready_or_kill(&mut next, p, &log, readers) => r,
                        };
                        if let Err(e) = checked {
                            tracing::warn!("Xray restart failed its start check: {e:#}");
                            code = next.try_wait().ok().flatten().and_then(|s| s.code());
                            last_error = Some(format!("{e:#}"));
                            continue;
                        }
                    }
                    let _ = ev.send(CoreEvent::Started { pid: next.id().unwrap_or(0) });
                    let _ = pid_tx.send(next.id().unwrap_or(0));
                    let _ = run_tx.send(true);
                    child = next;
                    break;
                }
            }
        });
        let _ends_on_drop = cancel.clone().drop_guard();
        Ok(Self { events, running, pid, cancel, task, _ends_on_drop, bin, live })
    }

    /// The loopback port of this core's traffic counters, when its config has them.
    pub fn metrics_port(&self) -> Option<u16> {
        self.live.config()["metrics"]["listen"].as_str()?.strip_prefix("127.0.0.1:")?.parse().ok()
    }

    /// A handle that can change the running core without holding on to the supervisor.
    pub fn handle(&self) -> LiveHandle {
        LiveHandle { bin: self.bin.clone(), live: self.live.clone() }
    }

    pub async fn set_rules(&self, rules: Vec<serde_json::Value>) -> Result<()> {
        self.handle().set_rules(rules).await
    }

    pub fn rules(&self) -> Vec<serde_json::Value> {
        self.handle().rules()
    }

    pub async fn stop(self) {
        self.cancel.cancel();
        let _ = self.task.await;
    }
}

/// The tag of the way out to the server in every config. The running core's may carry a suffix, see `Live`.
const PROXY_TAG: &str = "proxy";

fn socks_port(cfg: &serde_json::Value) -> Option<u16> {
    cfg["inbounds"].as_array()?.iter().find(|i| i["tag"] == "in-socks")?["port"].as_u64()?.try_into().ok()
}

/// A core's config and how the running process differs from it.
///
/// The config is what a restart after a crash runs, kept current as things change. In the running process the server
/// can have moved to another outbound tag ("proxy~2"): Xray can't replace an outbound in place, so a new one is
/// added, the rules move to it at once, and the old one goes. Nothing in between is without a way out.
struct Live {
    state: std::sync::Mutex<LiveState>,
    /// One change at a time.
    turn: tokio::sync::Mutex<()>,
}

struct LiveState {
    config: serde_json::Value,
    tag: String,
    seq: u32,
}

impl Live {
    fn new(config: serde_json::Value) -> Self {
        Self { state: std::sync::Mutex::new(LiveState { config, tag: PROXY_TAG.into(), seq: 1 }), turn: Default::default() }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, LiveState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn config(&self) -> serde_json::Value {
        self.state().config.clone()
    }

    /// The config for a new process, where the server is back on its usual tag.
    fn restart(&self) -> serde_json::Value {
        let mut s = self.state();
        s.tag = PROXY_TAG.into();
        s.config.clone()
    }
}

/// The rules as the running core needs them: the API's own rule first, "proxy" under its live tag, and since the
/// core's default way out can be gone by now, everything else to that tag last.
pub fn live_rules(rules: &[serde_json::Value], tag: &str) -> Vec<serde_json::Value> {
    use serde_json::json;
    std::iter::once(crate::xray::config::ctl_rule())
        .chain(rules.iter().cloned().map(|mut r| {
            if r["outboundTag"] == PROXY_TAG {
                r["outboundTag"] = json!(tag);
            }
            r
        }))
        .chain((tag != PROXY_TAG).then(|| json!({ "type": "field", "network": "tcp,udp", "outboundTag": tag })))
        .collect()
}

fn without_ctl(rules: Vec<serde_json::Value>) -> Vec<serde_json::Value> {
    let own = crate::xray::config::ctl_rule();
    rules.into_iter().filter(|r| *r != own).collect()
}

/// A server added to a running core that carries nothing yet.
pub struct Staged {
    tag: String,
    outbound: serde_json::Value,
    /// Started early, for the rules that make it live.
    rules: Option<api::Call>,
}

/// How often a server that's no longer live is checked for traffic.
const RETIRE_CHECK: Duration = Duration::from_secs(60);

/// Changes a running core in place: its rules, server and local ports.
#[derive(Clone)]
pub struct LiveHandle {
    bin: PathBuf,
    live: std::sync::Arc<Live>,
}

impl LiveHandle {
    /// Whether both belong to the same core.
    pub fn same(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.live, &other.live)
    }

    pub fn config(&self) -> serde_json::Value {
        self.live.config()
    }

    fn ctl(&self) -> Result<crate::xray::config::Ctl> {
        crate::xray::config::Ctl::of(&self.live.config()).context("This core was started without its API")
    }

    /// Without the API's own rule, which `set_rules` adds itself.
    pub fn rules(&self) -> Vec<serde_json::Value> {
        without_ctl(self.live.config()["routing"]["rules"].as_array().cloned().unwrap_or_default())
    }

    fn save_rules(&self, rules: &[serde_json::Value]) {
        self.live.state().config["routing"]["rules"] = std::iter::once(crate::xray::config::ctl_rule()).chain(rules.iter().cloned()).collect();
    }

    /// Swaps the routing rules of the running core.
    pub async fn set_rules(&self, rules: Vec<serde_json::Value>) -> Result<()> {
        let _turn = self.live.turn.lock().await;
        let rules = without_ctl(rules);
        let tag = self.live.state().tag.clone();
        api::set_rules(&self.bin, &self.ctl()?, &live_rules(&rules, &tag)).await?;
        self.save_rules(&rules);
        Ok(())
    }

    /// Adds a server next to the live one. `outbound` is tagged "proxy", as in a config.
    pub async fn stage(&self, outbound: serde_json::Value) -> Result<Staged> {
        let _turn = self.live.turn.lock().await;
        let tag = {
            let mut s = self.live.state();
            s.seq += 1;
            format!("{PROXY_TAG}~{}", s.seq)
        };
        let mut tagged = outbound.clone();
        tagged["tag"] = serde_json::json!(tag);
        let ctl = self.ctl()?;
        let rules = api::Call::rules(&self.bin, &ctl).ok();
        api::add_outbound(&self.bin, &ctl, &tagged).await?;
        Ok(Staged { tag, outbound, rules })
    }

    /// Sends what comes in through one local port to the staged server, to check it while the live one carries on.
    pub async fn try_staged(&self, staged: &Staged, inbound: &str) -> Result<()> {
        let _turn = self.live.turn.lock().await;
        let tag = self.live.state().tag.clone();
        let mut rules = live_rules(&self.rules(), &tag);
        rules.insert(1, serde_json::json!({ "type": "field", "inboundTag": [inbound], "outboundTag": staged.tag }));
        api::set_rules(&self.bin, &self.ctl()?, &rules).await
    }

    /// Takes a staged server out again.
    pub async fn unstage(&self, staged: Staged) {
        let _turn = self.live.turn.lock().await;
        let tag = self.live.state().tag.clone();
        let Ok(ctl) = self.ctl() else { return };
        let _ = api::set_rules(&self.bin, &ctl, &live_rules(&self.rules(), &tag)).await;
        let _ = api::remove_outbound(&self.bin, &ctl, &staged.tag).await;
    }

    /// Makes the staged server the live one. Connections open through the old one carry on until they end or are
    /// reset. On failure the old one stays.
    pub async fn go_live(&self, mut staged: Staged) -> Result<()> {
        let turn = self.live.turn.lock().await;
        let ctl = self.ctl()?;
        let old = self.live.state().tag.clone();
        let call = match staged.rules.take() {
            Some(c) => Ok(c),
            None => api::Call::rules(&self.bin, &ctl),
        };
        let set = match call {
            Ok(c) => c.set_rules(&live_rules(&self.rules(), &staged.tag)).await,
            Err(e) => Err(e),
        };
        if let Err(e) = set {
            drop(turn);
            self.unstage(staged).await;
            return Err(e);
        }
        {
            let mut s = self.live.state();
            // A crash in between started a core that never had the staged server. Its config is what counts then.
            if let Some(o) = s.config["outbounds"].as_array_mut().and_then(|l| l.iter_mut().find(|o| o["tag"] == PROXY_TAG)) {
                *o = staged.outbound;
            }
            s.tag = staged.tag;
        }
        let me = self.clone();
        tokio::spawn(async move { me.retire(&old, RETIRE_CHECK).await });
        Ok(())
    }

    /// Takes a server that's no longer live out once nothing has come back through it for five checks. Since 26.12.22
    /// Xray cuts the connections of an outbound that's taken out, so this waits for them.
    pub async fn retire(&self, tag: &str, every: Duration) {
        let mut last = None;
        let mut quiet = 0;
        while quiet < 5 {
            tokio::time::sleep(every).await;
            let port = self.live.config()["metrics"]["listen"].as_str().and_then(|l| l.rsplit_once(':')?.1.parse().ok());
            let Some(port) = port else { break };
            // No answer: that core has ended, and one started after it never had this server.
            let Ok(now) = super::stats::through(port, tag).await else { break };
            quiet = if last == Some(now) { quiet + 1 } else { 0 };
            last = Some(now);
        }
        if self.live.state().tag != tag
            && let Ok(ctl) = self.ctl()
        {
            let _ = api::remove_outbound(&self.bin, &ctl, tag).await;
        }
    }

    /// Takes the outbound this PC dials through out and puts it back, so the next connection through it is a new one.
    /// For a session that isn't live yet.
    pub async fn redial(&self) -> Result<()> {
        let _turn = self.live.turn.lock().await;
        let ctl = self.ctl()?;
        let via = format!("{PROXY_TAG}-via");
        let config = self.live.config();
        let find = |tag: &str| config["outbounds"].as_array().into_iter().flatten().find(|o| o["tag"] == tag).cloned();
        let outbound = find(&via).or_else(|| find(PROXY_TAG)).context("This core has no server")?;
        api::remove_outbound(&self.bin, &ctl, outbound["tag"].as_str().unwrap_or(PROXY_TAG)).await?;
        api::add_outbound(&self.bin, &ctl, &outbound).await
    }

    pub async fn swap_server(&self, outbound: serde_json::Value) -> Result<()> {
        let staged = self.stage(outbound).await?;
        self.go_live(staged).await
    }

    /// Opens, closes and changes the core's local ports to match `wanted`. Ports that stay the same aren't touched,
    /// and their open connections carry on. Xray closes those of a port that
    /// goes. When a new port can't open, the ports go back to what they were.
    pub async fn set_local(&self, wanted: &[serde_json::Value]) -> Result<()> {
        let _turn = self.live.turn.lock().await;
        let ctl = self.ctl()?;
        let mine = |i: &&serde_json::Value| matches!(i["tag"].as_str(), Some("in-socks" | "in-http" | "in-system"));
        let all = self.live.config()["inbounds"].as_array().cloned().unwrap_or_default();
        let have: Vec<serde_json::Value> = all.iter().filter(mine).cloned().collect();
        let gone: Vec<&serde_json::Value> = have.iter().filter(|i| !wanted.contains(i)).collect();
        let new: Vec<&serde_json::Value> = wanted.iter().filter(|i| !have.contains(i)).collect();
        let tags = |l: &[&'_ serde_json::Value]| l.iter().filter_map(|i| i["tag"].as_str().map(str::to_string)).collect::<Vec<_>>();
        let close = async |tags: Vec<String>| match tags.is_empty() {
            true => Ok(()),
            false => api::remove_inbounds(&self.bin, &ctl, &tags.iter().map(String::as_str).collect::<Vec<_>>()).await,
        };
        let open = if new.is_empty() { None } else { Some(api::Call::inbounds(&self.bin, &ctl)?) };
        close(tags(&gone)).await?;
        if let Some(open) = open
            && let Err(e) = open.add_inbounds(&new).await
        {
            let _ = close(tags(&new)).await;
            if !gone.is_empty() {
                let _ = api::Call::inbounds(&self.bin, &ctl)?.add_inbounds(&gone).await;
            }
            return Err(e);
        }
        let rest = all.iter().filter(|i| !mine(i)).cloned();
        self.live.state().config["inbounds"] = wanted.iter().cloned().chain(rest).collect();
        Ok(())
    }
}

#[cfg(test)]
mod port_tests {
    use super::*;

    #[test]
    fn two_engines_starting_together_get_different_ports() {
        let mut seen = std::collections::HashSet::new();
        for _ in 0..20 {
            for p in free_ports(40).unwrap() {
                assert!(seen.insert(p), "{p} was given out twice");
            }
        }
    }

    #[test]
    fn a_free_port_never_repeats_a_taken_one() {
        for _ in 0..50 {
            let taken = free_ports(2).unwrap();
            let p = free_port_except(&taken).unwrap();
            assert!(!taken.contains(&p));
        }
    }

    #[test]
    fn listeners_are_read_from_linux_tables() {
        let t = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:2A30 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 4242 1 0\n   1: 0100007F:2A30 0100007F:C350 01 00000000:00000000 00:00000000 00000000  1000        0 77 1 0\n";
        assert_eq!(listeners(t, 10800), ["4242"]);
        assert!(listeners(t, 50000).is_empty());
    }

    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    #[test]
    fn a_listener_is_found_with_its_process() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        assert_eq!(listening_pids(port), Some(vec![std::process::id()]));
    }
}

#[cfg(all(test, windows))]
mod owner_tests {
    use super::*;

    const XRAY: u32 = 4242;

    /// A port that answers, and a wait on it whose listener table is scripted.
    async fn wait_with(table: Vec<Option<Vec<u32>>>, exit_after: Option<usize>) -> (Result<()>, Duration) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let mut reads = table.into_iter();
        let mut last = None;
        let mut ticks = 0usize;
        let t0 = Instant::now();
        let r = port_open(
            port,
            Duration::from_millis(400),
            Some(XRAY),
            || {
                ticks += 1;
                exit_after.filter(|n| ticks > *n).map(|_| "exit code: 1".to_string())
            },
            || false,
            || {
                if let Some(next) = reads.next() {
                    last = next;
                }
                last.clone()
            },
        )
        .await;
        drop(l);
        (r, t0.elapsed())
    }

    #[tokio::test]
    async fn xray_listening_is_ready_at_once() {
        let (r, took) = wait_with(vec![Some(vec![XRAY])], None).await;
        assert!(r.is_ok());
        assert!(took < Duration::from_millis(300), "{took:?}");
    }

    #[tokio::test]
    async fn another_app_listening_is_never_ready() {
        let text = format!("{:#}", wait_with(vec![Some(vec![77])], None).await.0.unwrap_err());
        assert!(text.contains("did not open port") && text.contains("another app (process 77)"), "{text}");
    }

    #[tokio::test]
    async fn an_unknown_owner_is_never_ready() {
        for table in [vec![None], vec![Some(vec![])]] {
            let text = format!("{:#}", wait_with(table, None).await.0.unwrap_err());
            assert!(text.contains("did not open port") && text.contains("didn't say which app"), "{text}");
        }
    }

    #[tokio::test]
    async fn an_owner_that_becomes_known_is_ready() {
        let (r, _) = wait_with(vec![None, None, Some(vec![]), Some(vec![XRAY])], None).await;
        assert!(r.is_ok());
    }

    #[tokio::test]
    async fn a_listener_with_another_pid_then_xray_is_ready() {
        let (r, _) = wait_with(vec![Some(vec![77]), Some(vec![77, XRAY])], None).await;
        assert!(r.is_ok());
    }

    #[tokio::test]
    async fn an_exit_during_the_check_wins() {
        let text = format!("{:#}", wait_with(vec![None], Some(20)).await.0.unwrap_err());
        assert!(text.contains("Xray stopped while starting"), "{text}");
    }

    #[test]
    fn owner_is_decided_from_the_listener_table() {
        assert_eq!(owner_of(Some(vec![1, XRAY]), XRAY), Owner::Xray);
        assert_eq!(owner_of(Some(vec![1]), XRAY), Owner::Other(vec![1]));
        assert_eq!(owner_of(Some(vec![]), XRAY), Owner::Unknown);
        assert_eq!(owner_of(None, XRAY), Owner::Unknown);
    }
}

#[cfg(test)]
mod start_log_tests {
    use super::StartLog;

    #[test]
    fn keeps_the_last_errors_without_timestamps_or_visited_sites() {
        let mut log = StartLog::default();
        log.note("Xray 26.11.9 (Xray, Penetrates Everything.) Custom (go1.25 windows/amd64)", false);
        log.note("2026/12/05 10:00:00.123456 [Warning] core: Xray 26.11.9 started", false);
        log.note("2026/12/05 10:00:01.000000 from 127.0.0.1:50000 accepted tcp:site.example:443 [in-socks >> proxy]", false);
        assert_eq!(log.said(), None);
        for n in 1..=4 {
            log.note(&format!("2026/12/05 10:00:0{n}.000000 [Error] proxy/tun: Interface configuration failed, retrying attempt {n}/15"), false);
        }
        log.note("Failed to start: main: failed to start server > bind: Only one usage of each socket address", false);
        let said = log.said().unwrap();
        assert!(said.starts_with("[Error] proxy/tun: Interface configuration failed, retrying attempt 3/15 | "), "{said}");
        assert!(said.ends_with("| Failed to start: main: failed to start server > bind: Only one usage of each socket address"), "{said}");
    }

    #[test]
    fn wintun_creating_the_adapter_counts_as_tun_setup_and_its_first_miss_is_dropped() {
        let mut log = StartLog::default();
        assert_eq!(log.tun_step(), None);
        log.note("2026/12/08 21:15:00.000000 [Warning] core: Xray 26.11.9 started", false);
        log.note("Failed to find matching adapter name: Element not found. (Code 0x00000490)", true);
        log.note("Using existing driver 0.14", true);
        log.note("Creating adapter", true);
        assert_eq!(log.tun_step(), Some("Wintun was still creating it"));
        assert_eq!(log.said().unwrap(), "Using existing driver 0.14 | Creating adapter");
        log.note("2026/12/08 21:15:09.000000 [Error] proxy/tun: Interface configuration failed, retrying attempt 1/15 > Element not found.", false);
        assert_eq!(log.tun_step(), Some("Xray was still retrying its settings"));
    }

    #[test]
    fn keeps_a_crash_reason_over_its_stack_and_drops_warnings() {
        let mut log = StartLog::default();
        log.note("2026/12/05 10:00:00.000000 [Warning] proxy/shadowsocks: tcp:visited.example:443 failed", false);
        log.note("panic: runtime error: invalid memory address", true);
        log.note("", true);
        log.note("goroutine 1 [running]:", true);
        log.note("github.com/xtls/xray-core/proxy/tun.(*Handler).Start(...)", true);
        log.note("\tC:/build/xray-core/proxy/tun/handler.go:120 +0x1d", true);
        let said = log.said().unwrap();
        assert!(said.starts_with("panic: runtime error"), "{said}");
        assert!(!said.contains("visited.example"), "{said}");
    }
}
