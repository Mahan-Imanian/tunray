# core

The engine for TunRay, written in Rust. It imports server links and subscriptions, tests servers through Xray-core, and opens a verified connection with authenticated local SOCKS5 and HTTP ports.

Status: proxy, Whole PC and VPN modes are wired to the desktop app. VPN mode runs through the `tunray-svc` service and has had one full live run, on Windows 11. See `../docs/design/plan.md`.

## Layout

- `crates/vpn-core`: the library.
  - `parse`: link and subscription parser. It handles `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`/`hy2://` and `wireguard://`, and plain or base64 subscription lists. It keeps unknown fields, and reports bad lines one by one instead of failing the whole import.
  - `xray::config`: generates Xray configs. The local inbounds listen on loopback (or every interface when sharing is on), with a password unless it is turned off; optional multiplexing where the server allows it.
  - `xray::core`: pinned cores with SHA-256 checks, staged updates and automatic rollback when the health check fails.
  - `xray::process`: runs Xray as a child process and restarts it with backoff after a crash.
  - `tester`: TCP ping and real delay through Xray, with a concurrency limit, cancellation and progress.
  - `connect`: opens a session that reports connected only after a real request passes through it, retrying quick handshake failures but not timeouts. `switch_on` proves the new server on spare ports, then moves it onto the same fixed local ports.
  - `sysproxy`: sets the Windows system proxy. The previous settings are written to a journal and flushed to disk before anything changes, then restored on disconnect, on shutdown, or on the next start after a crash.
  - `v2rayn`: imports servers and groups from a v2rayN database (`guiNDB.db`). v2rayN itself is only read.
  - `apps`: finds NekoRay installs (and its Throne forks) and imports their profiles, read-only. Pasted Clash YAML and sing-box JSON configs are parsed here too.
  - `netenv`: a read-only scan of network adapters, other VPN or proxy apps and a Windows proxy set by another app, plus the free subnet VPN mode would use.
  - `routing`: user rules (`domain:`, `full:`, `keyword:` or an IP range) with proxy, direct or block actions; Global mode; built-in presets; and the matcher that tells the app which rule a connection hit.
  - `journal`: a write-ahead journal for system settings VPN mode changes, restored after a crash.
- `crates/vpn-ipc`: the message types shared by the engine and the app.
- `crates/vpnd`: the engine process, built as `tunrayd.exe`. It runs once per Windows user, listens on `\\.\pipe\tunray.<user>` (local clients only), keeps the server list, subscriptions and test results, and pushes state, test progress and notices to the app. In VPN mode it drives `tunray-svc` over its pipe.
- `crates/vpnctl`: a command-line front end for the engine.
- `crates/vpn-svc`: `tunray-svc.exe`, a LocalSystem Windows service (`TunRaySvc`) that runs VPN mode for the unelevated engine, so VPN mode needs no UAC prompt. It listens on `\\.\pipe\tunray.svc` (SYSTEM, Administrators and interactive users only; remote clients refused) and accepts only `hello`, `status`, `stop` and `start` with a typed server, routing rules, an optional DNS address and MTU. It builds the Xray config itself, refuses while another VPN adapter is active, journals and restores the "weak host send" setting, runs the pinned Xray copied into `%ProgramData%\TunRay` (SYSTEM and Administrators only), and checks a real request through the tunnel before it reports success. `tunray-svc install` and `uninstall` are run by the installer; `tunray-svc run-console` serves the pipe in a window for debugging. A `start` with `kill_switch` (service protocol 2, reported by `hello`) adds Windows Filtering Platform filters in a dynamic session that block traffic outside TunRay's adapters, cores and the service itself until `stop`, or until no client has had the pipe open for 30 s. Windows removes them when the service process ends. The engine sends it when the kill switch setting is on, to a service that reports protocol 2 or later. `lookup` looks server names up from the service, over HTTPS while the kill switch is on.

## Setup

Xray is not committed. Put a pinned build in `cores/<version>/xray.exe`, and Wintun 0.14.1 (`wintun.dll`, from wintun.net) next to it for VPN mode; the expected hashes are in `crates/vpn-core/src/xray/core.rs`. The pinned version is Xray-core 26.12.31.

```
cargo build --release
cargo test
```

## tunrayd

The desktop app starts `tunrayd` when it isn't running. To run it by hand:

```
target/release/tunrayd
```

The protocol is one JSON object per line. Requests look like `{"id":1,"req":{"type":"get_state"}}` and get `{"id":1,"ok":true,"data":...}` back. Events arrive as `{"event":{"type":"test_result",...}}`. The request and event types are in `crates/vpn-ipc/src/lib.rs`. Besides state and test events, the engine pushes per-site activity (parsed from Xray's access log, at most once a second), log lines, and a health point every 30 s while connected. `get_settings` and `set_settings` carry the rules, test options, local ports, subscription and start-up options; changes that affect the connection reconnect a live session. `update_subs`, `edit_sub`, `remove_sub` and `rename_server` manage subscriptions and names, and `set_vpn_mode` switches VPN mode on or off. While connected, the engine checks the server every 30 s. It looks again after 5 s on a miss, and checks within seconds after sleep (seen as a gap between its one-second ticks) or a network change (the set of active adapters and addresses changed). When the server stops answering it reconnects, then tries the fastest working servers, and keeps the live session until one passes (`crates/vpnd/src/resilience.rs`). Data lives in `%LOCALAPPDATA%\app.tunray.desktop`. Data in the older `app.vpn-app.desktop` and `vpn-app` folders is moved there on first start.

## vpnctl

```
vpnctl import <file | url | link> [--proxy http://127.0.0.1:10881] [--append]
vpnctl list
vpnctl test [--ping] [-j 16] [--timeout 6]
vpnctl speed [number | name ...] [--mb 10] [--secs 10] [--url address]
vpnctl connect <number | name | fastest> [--port 1080]
vpnctl config <number> [--out file] [--tun]
vpnctl core
vpnctl env
vpnctl svc <hello | status | start <number> [--dns ip] [--mtu n] [--kill-switch [--allow-lan]] [--hold] | lookup <name>... | stop> [--any-owner]
vpnctl tun-test <number> --dir <folder> [--minutes 15] [--chain]   (run as administrator)
```

Servers are stored in `%LOCALAPPDATA%\app.tunray.desktop\profiles.json`, outside the repo. `vpnctl config` masks secrets unless you pass `--out`. With `--tun` it builds the VPN-mode config and has Xray validate it without starting anything. `vpnctl speed` downloads through each server in turn, from Cloudflare's speed test unless you pass `--url`. `vpnctl env` shows adapters, conflicting apps and the subnet VPN mode would use; it changes nothing. `vpnctl tun-test` is the live VPN-mode test. It needs administrator rights and ends itself when the `heartbeat` file in `--dir` is older than 60 s, when `control` says `stop`, or at the time limit. It then restores the journal and writes `report.json`.

## Known limits

- Hysteria2 links are parsed, but Xray configs aren't generated for them yet; tests report them as unsupported.
- With another VPN running (for example Hotspot Shield), TCP ping measures the path to that VPN's adapter, not to the server. Real delay is the number to trust.
