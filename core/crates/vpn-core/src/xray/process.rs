use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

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

/// Starts Xray waiting for its config on stdin; it does nothing until the config arrives.
fn start_waiting(bin: &std::path::Path) -> Result<Child> {
    let mut cmd = Command::new(bin);
    cmd.args(["run", "-config", "stdin:"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let child = cmd.spawn().with_context(|| format!("starting {}", bin.display()))?;
    #[cfg(windows)]
    if !job::adopt(&child) {
        tracing::warn!("could not tie Xray to the engine's job object");
    }
    Ok(child)
}

/// Xray processes already started and waiting for a config. From an engine without a console, as the installed one
/// runs, Windows takes ~250 ms to create each process; keeping two ready moves that wait off connects, switches and tests.
static SPARES: std::sync::Mutex<Vec<(PathBuf, Child)>> = std::sync::Mutex::new(Vec::new());
const SPARES_WANTED: usize = 2;

fn take_spare(bin: &std::path::Path) -> Option<Child> {
    let mut spares = SPARES.lock().unwrap_or_else(|e| e.into_inner());
    // A spare that exited, or one for another Xray version, is no use.
    spares.retain_mut(|(b, c)| b == bin && matches!(c.try_wait(), Ok(None)));
    spares.pop().map(|(_, c)| c)
}

/// Tops the spares back up in the background.
pub fn prewarm(bin: &std::path::Path) {
    let Ok(handle) = tokio::runtime::Handle::try_current() else { return };
    let bin = bin.to_path_buf();
    handle.clone().spawn_blocking(move || {
        let _rt = handle.enter();
        loop {
            let have = SPARES.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(b, _)| *b == bin).count();
            if have >= SPARES_WANTED {
                return;
            }
            match start_waiting(&bin) {
                Ok(c) => SPARES.lock().unwrap_or_else(|e| e.into_inner()).push((bin.clone(), c)),
                Err(_) => return,
            }
        }
    });
}

pub async fn spawn(bin: &std::path::Path, config: &serde_json::Value) -> Result<Child> {
    let mut child = match take_spare(bin) {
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
    let start = Instant::now();
    while start.elapsed() < timeout {
        // On Windows a connect to a closed local port is retried for ~500 ms before it fails, so each try is capped and
        // repeated instead; once Xray listens, the connect completes in well under a millisecond.
        if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_millis(25), tokio::net::TcpStream::connect(("127.0.0.1", port))).await {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("Xray did not open port {port} within {} ms", timeout.as_millis())
}

/// Like `wait_port`, but returns as soon as Xray exits instead of waiting out the timeout.
pub async fn wait_port_or_exit(child: &mut Child, port: u16, timeout: Duration) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        // Capped for the same reason as in wait_port.
        if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_millis(25), tokio::net::TcpStream::connect(("127.0.0.1", port))).await {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            bail!("Xray stopped while starting ({status})");
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    bail!("Xray did not open port {port} within {} ms", timeout.as_millis())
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

pub fn free_ports(n: usize) -> Result<Vec<u16>> {
    let listeners: Vec<std::net::TcpListener> = (0..n).map(|_| std::net::TcpListener::bind("127.0.0.1:0")).collect::<std::io::Result<_>>()?;
    Ok(listeners.iter().map(|l| l.local_addr().map(|a| a.port()).unwrap_or(0)).collect())
}

fn pipe_logs(child: &mut Child, tx: broadcast::Sender<CoreEvent>) {
    for reader in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)]
        .into_iter()
        .flatten()
    {
        let tx = tx.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = tx.send(CoreEvent::Log(l));
            }
        });
    }
}

pub struct Supervisor {
    pub events: broadcast::Sender<CoreEvent>,
    pub running: watch::Receiver<bool>,
    pub pid: watch::Receiver<u32>,
    cancel: CancellationToken,
    task: tokio::task::JoinHandle<()>,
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
        pipe_logs(&mut child, events.clone());
        if let Some(p) = opts.ready_port
            && let Err(e) = wait_port_or_exit(&mut child, p, Duration::from_secs(8)).await
        {
            let _ = child.kill().await;
            return Err(e);
        }
        let _ = events.send(CoreEvent::Started { pid: child.id().unwrap_or(0) });
        let _ = pid_tx.send(child.id().unwrap_or(0));
        let _ = run_tx.send(true);

        let ev = events.clone();
        let c = cancel.clone();
        let task = tokio::spawn(async move {
            let mut child = child;
            let mut recent: Vec<Instant> = Vec::new();
            loop {
                tokio::select! {
                    _ = c.cancelled() => {
                        let _ = child.kill().await;
                        let _ = run_tx.send(false);
                        return;
                    }
                    status = child.wait() => {
                        let _ = run_tx.send(false);
                        let code = status.ok().and_then(|s| s.code());
                        recent.retain(|t| t.elapsed() < opts.window);
                        recent.push(Instant::now());
                        let attempt = recent.len() as u32;
                        if attempt > opts.max_restarts {
                            let _ = ev.send(CoreEvent::Exited { code, restarting: false, attempt });
                            let _ = ev.send(CoreEvent::GaveUp { reason: format!("Xray stopped {attempt} times in {} s", opts.window.as_secs()) });
                            return;
                        }
                        let _ = ev.send(CoreEvent::Exited { code, restarting: true, attempt });
                        let backoff = Duration::from_millis(200 * 2u64.pow(attempt.saturating_sub(1).min(5)));
                        tokio::select! { _ = c.cancelled() => return, _ = tokio::time::sleep(backoff) => {} }
                        match spawn(&bin, &config).await {
                            Ok(mut next) => {
                                pipe_logs(&mut next, ev.clone());
                                if let Some(p) = opts.ready_port {
                                    let _ = wait_port(p, Duration::from_secs(8)).await;
                                }
                                let _ = ev.send(CoreEvent::Started { pid: next.id().unwrap_or(0) });
                                let _ = pid_tx.send(next.id().unwrap_or(0));
                                let _ = run_tx.send(true);
                                child = next;
                            }
                            Err(e) => {
                                let _ = ev.send(CoreEvent::GaveUp { reason: format!("could not restart Xray: {e:#}") });
                                return;
                            }
                        }
                    }
                }
            }
        });
        Ok(Self { events, running, pid, cancel, task })
    }

    pub async fn stop(self) {
        self.cancel.cancel();
        let _ = self.task.await;
    }
}
