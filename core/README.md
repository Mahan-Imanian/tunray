# core

The engine for vpn-app, written in Rust. It imports server links and subscriptions, tests servers through Xray-core, and opens a verified connection with authenticated local SOCKS5 and HTTP ports.

Status: M2 done (proxy and system-proxy modes, driven by the desktop app over a named pipe). M3 groundwork is in: VPN-mode configs, conflict detection and the change journal. VPN mode itself is not switched on yet, and there is no Windows service yet. See `../docs/plan.md`.

## Layout

- `crates/vpn-core`: the library.
  - `parse`: link and subscription parser. It handles `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`/`hy2://` and `wireguard://`, and plain or base64 subscription lists. It keeps unknown fields, and reports bad lines one by one instead of failing the whole import.
  - `xray::config`: generates Xray configs. The local inbounds listen on loopback only, with random credentials.
  - `xray::core`: pinned cores with SHA-256 checks, staged updates and automatic rollback when the health check fails.
  - `xray::process`: runs Xray as a child process and restarts it with backoff after a crash.
  - `tester`: TCP ping and real delay through Xray, with a concurrency limit, cancellation and progress.
  - `connect`: opens a session that reports connected only after a real request passes through it. Switching servers keeps the current session until the new one is verified.
  - `sysproxy`: sets the Windows system proxy. The previous settings are written to a journal and flushed to disk before anything changes, then restored on disconnect, on shutdown, or on the next start after a crash.
  - `v2rayn`: imports servers and groups from a v2rayN database (`guiNDB.db`). v2rayN itself is only read.
  - `apps`: finds other proxy apps on the PC and imports their profiles: NekoRay and Throne config folders, Clash YAML (Clash Verge, FlClash, Clash Party) and sing-box JSON (Hiddify). A pasted Clash or sing-box config goes through the same code. Everything is read-only.
  - `netenv`: a read-only scan of network adapters, other VPN or proxy apps and a Windows proxy set by another app, plus the free subnet VPN mode would use.
  - `routing`: user rules (`domain:`, `full:`, `keyword:` or an IP range) with proxy, direct or block actions; Global mode; built-in presets; and the matcher that tells the app which rule a connection hit.
  - `journal`: a write-ahead journal for system settings VPN mode changes, restored after a crash.
- `crates/vpn-ipc`: the message types shared by the engine and the app.
- `crates/vpnd`: the engine process. It runs once per Windows user, listens on `\\.\pipe\vpn-app.<user>` (local clients only), keeps the server list and test results, and pushes state, test progress and notices to the app.
- `crates/vpnctl`: a command-line front end for the engine.

## Setup

Xray is not committed. Put a pinned build in `cores/<version>/xray.exe`, and Wintun 0.14.1 (`wintun.dll`, from wintun.net) next to it for VPN mode; the expected hashes are in `crates/vpn-core/src/xray/core.rs`. The pinned version is Xray-core 26.11.9.

```
cargo build --release
cargo test
```

## vpnd

The desktop app starts `vpnd` when it isn't running. To run it by hand:

```
target/release/vpnd
```

The protocol is one JSON object per line. Requests look like `{"id":1,"req":{"type":"get_state"}}` and get `{"id":1,"ok":true,"data":...}` back. Events arrive as `{"event":{"type":"test_result",...}}`. The request and event types are in `crates/vpn-ipc/src/lib.rs`. Besides state and test events, the engine pushes per-site activity (parsed from Xray's access log, at most once a second), log lines, and a health point every 30 s while connected. `get_settings` and `set_settings` carry the rules and test options; saving rules reconnects a live session so they apply. While connected, the engine checks the server every 30 s. It looks again after 5 s on a miss, and checks within seconds after sleep (seen as a gap between its one-second ticks) or a network change (the set of active adapters and addresses changed). When the server stops answering it reconnects, then tries the fastest working servers, and keeps the live session until one passes (`crates/vpnd/src/resilience.rs`). Data lives in `%LOCALAPPDATA%\app.vpn-app.desktop`. Data in the older `%LOCALAPPDATA%\vpn-app` folder is moved there on first start.

## vpnctl

```
vpnctl import <file | url | link> [--proxy http://127.0.0.1:10808] [--append]
vpnctl list
vpnctl test [--ping] [-j 16] [--timeout 6]
vpnctl connect <number | name | fastest> [--port 1080]
vpnctl config <number> [--out file] [--tun]
vpnctl core
vpnctl env
vpnctl tun-test <number> --dir <folder> [--minutes 15] [--chain]   (run as administrator)
```

Servers are stored in `%LOCALAPPDATA%\app.vpn-app.desktop\profiles.json`, outside the repo. `vpnctl config` masks secrets unless you pass `--out`. With `--tun` it builds the VPN-mode config and has Xray validate it without starting anything. `vpnctl env` shows adapters, conflicting apps and the subnet VPN mode would use; it changes nothing. `vpnctl tun-test` is the live VPN-mode test. It needs administrator rights and ends itself when the `heartbeat` file in `--dir` is older than 60 s, when `control` says `stop`, or at the time limit. It then restores the journal and writes `report.json`.

## Known limits

- Hysteria2 links are parsed, but Xray configs aren't generated for them yet; tests report them as unsupported.
- With another VPN running (for example Hotspot Shield), TCP ping measures the path to that VPN's adapter, not to the server. Real delay is the number to trust.
