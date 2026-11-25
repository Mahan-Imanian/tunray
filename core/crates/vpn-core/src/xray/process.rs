use std::path::PathBuf;
use std::process::Stdio;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{broadcast, watch};
use tokio_util::sync::CancellationToken;

pub fn hide_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        cmd.creation_flags(0x0800_0000);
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

pub async fn spawn(bin: &std::path::Path, config: &serde_json::Value) -> Result<Child> {
    let mut cmd = Command::new(bin);
    cmd.args(["run", "-config", "stdin:"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    hide_window(&mut cmd);
    let mut child = cmd.spawn().with_context(|| format!("starting {}", bin.display()))?;
    let mut stdin = child.stdin.take().context("no stdin")?;
    stdin.write_all(&serde_json::to_vec(config)?).await?;
    drop(stdin);
    Ok(child)
}

pub async fn wait_port(port: u16, timeout: Duration) -> Result<()> {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    bail!("Xray did not open port {port} within {} ms", timeout.as_millis())
}

pub fn free_ports(n: usize) -> Result<Vec<u16>> {
    let listeners: Vec<std::net::TcpListener> = (0..n).map(|_| std::net::TcpListener::bind("127.0.0.1:0")).collect::<std::io::Result<_>>()?;
    Ok(listeners.iter().map(|l| l.local_addr().map(|a| a.port()).unwrap_or(0)).collect())
}

fn pipe_logs(child: &mut Child, tx: broadcast::Sender<CoreEvent>) {
    for reader in [child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)].into_iter().flatten() {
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
            && let Err(e) = wait_port(p, Duration::from_secs(8)).await {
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
