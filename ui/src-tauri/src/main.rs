#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::sync::{Mutex, mpsc, oneshot};

type Pending = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

struct Engine {
    next: AtomicU64,
    tx: Mutex<Option<mpsc::UnboundedSender<String>>>,
    pending: Pending,
    connected: AtomicBool,
}

fn vpnd_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("VPND_PATH") {
        return Some(PathBuf::from(p));
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let candidates = [
        exe_dir.join("vpnd.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/target/release/vpnd.exe"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/target/debug/vpnd.exe"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

fn spawn_vpnd() -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    let bin = vpnd_path().ok_or("The engine (vpnd.exe) is missing from the install folder")?;
    std::process::Command::new(bin).creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS).spawn().map_err(|e| format!("Couldn't start the engine: {e}"))?;
    Ok(())
}

async fn open_pipe(spawn: bool) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, String> {
    let name = vpn_ipc::pipe_name();
    let mut spawned = !spawn;
    for _ in 0..240 {
        match ClientOptions::new().open(&name) {
            Ok(c) => return Ok(c),
            Err(e) if e.raw_os_error() == Some(231) => {}
            Err(_) if !spawned => {
                spawn_vpnd()?;
                spawned = true;
            }
            Err(_) => {}
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    Err("The engine didn't start in time".into())
}

async fn run(app: AppHandle) {
    let mut first = true;
    loop {
        let client = match open_pipe(true).await {
            Ok(c) => c,
            Err(e) => {
                let _ = app.emit("vpnd-status", json!({ "connected": false, "error": e }));
                tokio::time::sleep(Duration::from_secs(2)).await;
                continue;
            }
        };
        let (read, mut write) = tokio::io::split(client);
        let (tx, mut rx) = mpsc::unbounded_channel::<String>();
        let engine = app.state::<Engine>();
        *engine.tx.lock().await = Some(tx);
        engine.connected.store(true, Ordering::Relaxed);
        let _ = app.emit("vpnd-status", json!({ "connected": true, "reconnected": !first }));
        first = false;
        let writer = tokio::spawn(async move {
            while let Some(mut line) = rx.recv().await {
                line.push('\n');
                if write.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let pending = engine.pending.clone();
        let mut lines = BufReader::new(read).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            if let Some(id) = msg.get("id").and_then(Value::as_u64) {
                if let Some(w) = pending.lock().await.remove(&id) {
                    let _ = w.send(msg);
                }
            } else if let Some(ev) = msg.get("event") {
                let _ = app.emit("vpnd-event", ev);
            }
        }
        writer.abort();
        *engine.tx.lock().await = None;
        engine.connected.store(false, Ordering::Relaxed);
        for (_, w) in pending.lock().await.drain() {
            let _ = w.send(json!({ "ok": false, "data": "The engine stopped" }));
        }
        let _ = app.emit("vpnd-status", json!({ "connected": false }));
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

#[tauri::command]
fn link_status(engine: State<'_, Engine>) -> Value {
    json!({ "connected": engine.connected.load(Ordering::Relaxed) })
}

#[tauri::command]
async fn rpc(engine: State<'_, Engine>, req: Value) -> Result<Value, String> {
    let id = engine.next.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = oneshot::channel();
    engine.pending.lock().await.insert(id, tx);
    let line = serde_json::to_string(&json!({ "id": id, "req": req })).map_err(|e| e.to_string())?;
    let sent = engine.tx.lock().await.as_ref().map(|t| t.send(line).is_ok()).unwrap_or(false);
    if !sent {
        engine.pending.lock().await.remove(&id);
        return Err("Not connected to the engine yet".into());
    }
    let reply = tokio::time::timeout(Duration::from_secs(120), rx).await.map_err(|_| "The engine didn't answer".to_string())?.map_err(|_| "The engine stopped".to_string())?;
    if reply.get("ok").and_then(Value::as_bool) == Some(true) {
        Ok(reply.get("data").cloned().unwrap_or(Value::Null))
    } else {
        Err(reply.get("data").and_then(Value::as_str).unwrap_or("Request failed").to_string())
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Engine { next: AtomicU64::new(1), tx: Mutex::new(None), pending: Arc::default(), connected: AtomicBool::new(false) })
        .invoke_handler(tauri::generate_handler![rpc, link_status])
        .setup(|app| {
            tauri::async_runtime::spawn(run(app.handle().clone()));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to start the app");
}
