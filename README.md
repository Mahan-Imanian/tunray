# TunRay

A Windows desktop client for your own Xray servers (VLESS + REALITY, XHTTP, WebSocket, Trojan, Shadowsocks and more). You bring the servers: paste share links, add a subscription, or bring over what you already have in v2rayN or NekoRay.

Status: proxy, Whole PC and VPN modes are built. VPN mode has not had a full live run yet (see Known limits). See `docs/plan.md` for the milestones.

## Features

- **Servers:** import share links (`vless://`, `vmess://`, `trojan://`, `ss://`), base64 lists, subscription addresses and whole Clash or sing-box configs. Ctrl V anywhere adds what's on the clipboard. Add servers also lists v2rayN and NekoRay installs on the PC and imports from them without changing them. Servers can be renamed in place.
- **Subscriptions:** each subscription address is kept and downloaded again on demand (the Update button, Ctrl U, or per group in the sidebar) or automatically every 6, 12 or 24 hours. Servers the provider still lists keep their test results; new ones are added and dropped ones removed. Downloads can go through the live connection, with a direct fallback.
- **Testing:** real delay through Xray for every server, with live progress and a Stop button.
- **Connecting and switching:** double-click a server (or press Enter) to connect or switch. A switch proves the new server first and only then moves over, keeping the same local ports, so apps pointed at them carry on. If the new server doesn't answer, the current connection stays and the app says why in plain words. A pick made during a switch is queued.
- **Three modes:** App ports (only apps set to use the local SOCKS5 and HTTP ports), Whole PC (the Windows proxy, restored on disconnect and after a crash) and VPN mode (every app through a virtual adapter, run by a small Windows service the installer adds, so it needs no UAC prompt each time).
- **Local ports:** fixed (10880 SOCKS5, 10881 HTTP by default, so they don't clash with v2rayN), optional password, optional sharing with other devices on the network.
- **Recovery:** the connection is checked every 30 s. After sleep, a network change or two missed checks, the app reconnects, then moves to the fastest working server, keeping the current connection until a replacement answers.
- **Rules:** send sites direct, through the proxy or block them, with Iranian, Chinese and Russian direct presets and an ad block list. **Activity** shows every site reached this session and turns any of them into a rule. **Logs** can be filtered and copied with IP addresses hidden.
- **Settings:** connect when the app opens (last or fastest server), start with Windows in the tray, Windows proxy exceptions, multiplexing, log detail, test address and concurrency.
- **Languages:** English, Persian (right to left), Chinese and Russian.
- Ctrl K opens a command palette for everything above. Closing the window quits when not connected and keeps the app in the tray while connected.
- Settings › Help saves a diagnostics report with addresses, names and IDs removed.

## Layout

- `core/`: the Rust engine (`tunrayd`), the VPN-mode service (`tunray-svc`) and the `vpnctl` command line. See `core/README.md`.
- `ui/`: the desktop app, Tauri 2 with React.
- `docs/`: the plan, the product direction and design research.
- `design/`: earlier static prototypes.

## Quick start (development)

Needs Rust (MSVC toolchain), Node 24 and WebView2. Put the pinned Xray build and `wintun.dll` in `core/cores/26.11.9/` (see `core/README.md`).

```
cd ui
npm install
npx tauri dev
```

`npx tauri build` in `ui/` builds the engine and service and writes the installer to `src-tauri/target/release/bundle/nsis/`. `npm run dev` alone opens the UI in a browser with demo data.

Pushing a `v*` tag runs `.github/workflows/release.yml`, which fetches Xray and Wintun, checks them against the pinned hashes, runs the engine tests and attaches the installer to a draft GitHub release.

## Known limits

- VPN mode has not had a full live run through the service yet. It refuses to start while another VPN adapter is active.
- The installer installs for all users and asks for administrator rights, because of the VPN-mode service. VPN mode is unavailable if the app is installed outside Program Files.
- Hysteria2 servers are listed but can't be tested or used yet.
- Groups imported from a subscription address before subscriptions were saved can't be updated until you paste that address once more.
- Newer NekoBox builds keep profiles in a database that can't be read; the app says so and asks for share links instead.
- The installer is not signed yet, so Windows SmartScreen will warn about it. The app icon is a placeholder.
- Server names and engine messages are not translated.

## Licence

GPL-3.0. See `LICENSE`.
