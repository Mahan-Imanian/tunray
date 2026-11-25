<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
  <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
</picture>

TunRay is a Windows client for your own Xray servers: VLESS with REALITY or
XHTTP, WebSocket, gRPC, Trojan, Shadowsocks and VMess. Paste a link or a
subscription, test every server for real, and connect with one click.

[![CI](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml/badge.svg)](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?include_prereleases&label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: GPL-3.0](https://img.shields.io/github/license/Mahan-Imanian/tunray?color=3ec9be)](LICENSE)
![Windows 11](https://img.shields.io/badge/platform-Windows%2011-1c1c1e)

[**Download**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[How it works](docs/how-it-works.md) ·
[Contributing](CONTRIBUTING.md) ·
[Changelog](CHANGELOG.md)

<img src="docs/assets/demo.gif" alt="TunRay testing every server, connecting to the fastest one and switching to another without dropping the connection" width="900">

</div>

## What it does

You bring the servers. TunRay finds the ones that actually work from where
you are, connects through the one you pick, and keeps the connection up when
your network changes.

- **Real tests.** Every server is tested with a real request through Xray, not
  a TCP ping, so a server that's blocked on your network shows as failed.
  Tests run in parallel with live progress and can be stopped.
- **Connect only when it works.** TunRay reports "Protected" only after a real
  request has gone through the server.
- **Switch without breaking anything.** Double-click another server and
  TunRay proves it first, then moves over on the same local ports, so apps set
  to use them carry on. If the new server doesn't answer, you stay where you
  were and get one plain sentence saying why.
- **Three ways to use it.** App ports (only apps you point at the local SOCKS5
  and HTTP ports), Whole PC (the Windows proxy, put back on disconnect and
  after a crash) and VPN mode (every app, through a virtual adapter).
- **Subscriptions that stay current.** Update on demand with <kbd>Ctrl</kbd>
  <kbd>U</kbd> or every 6, 12 or 24 hours. Servers keep their test results
  across updates.
- **Recovers by itself.** After sleep, a network change or two missed checks,
  TunRay reconnects, then moves to the fastest working server, without dropping
  the current connection until a replacement answers.
- **Rules.** Send sites direct, through the proxy, or block them, with presets
  for Iranian, Chinese and Russian sites and a short ad block list. Activity
  shows every site your apps reached and turns any of them into a rule.
- **Imports from v2rayN and NekoRay** on the same PC, without changing them,
  and reads pasted share links, base64 lists and whole Clash or sing-box
  configs.
- **Speaks English, فارسی, 中文 and Русский**, with a right-to-left layout for
  Persian.
- Everything is reachable from the keyboard: <kbd>Ctrl</kbd> <kbd>K</kbd> opens
  a command palette for every action.

It stays on your PC. There are no accounts, no telemetry and no update checks.

## Screenshots

| Servers and the server menu | Overview while connected |
|---|---|
| ![The server list with the right-click menu open on one server](docs/screenshots/menu.png) | ![The overview page with the route, health chart and local ports](docs/screenshots/overview.png) |
| **Rules** | **Activity** |
| ![The rules page with presets and a site check](docs/screenshots/rules.png) | ![Every site reached this session, with its route](docs/screenshots/activity.png) |
| **Subscriptions** | **Command palette** |
| ![Settings showing subscriptions and automatic updates](docs/screenshots/settings.png) | ![The Ctrl K command palette](docs/screenshots/palette.png) |
| **Server list** | **Persian, right to left** |
| ![The server list after a test](docs/screenshots/servers.png) | ![The server list in Persian](docs/screenshots/persian.png) |

<sub>The animation and screenshots come from the built-in demo backend, which
uses made-up servers and shows a <b>Demo data</b> tag. No real server details
appear in them.</sub>

## Install

1. Download `TunRay_<version>_x64-setup.exe` from
   [**Releases**](https://github.com/Mahan-Imanian/tunray/releases/latest).
2. Run it. It installs for all users and asks for administrator rights once,
   because it also installs the small service that runs VPN mode.
3. Open TunRay from the Start menu and add your servers: paste links with
   <kbd>Ctrl</kbd> <kbd>V</kbd>, add a subscription address, or import from
   v2rayN or NekoRay.

Requirements: Windows 11, 64-bit, with Microsoft Edge WebView2 (built
into Windows 11). Windows 10 should work but hasn't been tested yet.

### About the "Windows protected your PC" warning

The installer isn't code-signed yet, so Windows SmartScreen will probably say
**"Windows protected your PC"** the first time. Choose **More info**, then
**Run anyway**.

- Only download TunRay from this repository's
  [Releases page](https://github.com/Mahan-Imanian/tunray/releases). Copies
  elsewhere could be modified.
- Release installers are built by
  [GitHub Actions](https://github.com/Mahan-Imanian/tunray/actions/workflows/release.yml)
  from the tagged source, and the Xray and Wintun binaries inside are checked
  against pinned SHA-256 hashes during the build.

### Known limitations

- No release has been published yet. Until then, build it from source (see
  [Contributing](CONTRIBUTING.md)).
- VPN mode hasn't had a full live run through the service yet. It refuses to
  start while another VPN adapter is active, and it's unavailable if TunRay is
  installed outside Program Files.
- Hysteria2 servers are listed but can't be tested or used yet.
- Newer NekoBox builds keep their profiles in a database TunRay can't read;
  paste their share links instead.
- The translations haven't been reviewed by native speakers yet. Server names
  and engine messages stay in English.

## Using it

1. Add servers. TunRay groups them by subscription.
2. Press **Test all**. Working servers show their delay; the fastest are at the
   top when you sort by delay.
3. Double-click a server, press <kbd>Enter</kbd>, or use **Connect** in the
   sidebar. The sidebar shows the path from this PC through the server.
4. Pick who uses the connection in the sidebar: **Apps**, **Whole PC** or
   **VPN**.

Right-click a server to connect, test, rename, copy its name, show only its
group or remove it. <kbd>F2</kbd> renames and <kbd>Del</kbd> removes.

### Settings

| Setting | What it does |
|---|---|
| Language | English, فارسی, 中文 or Русский. |
| Connection | App ports, Whole PC or VPN mode; automatic recovery; connect when the app opens (last or fastest server); start with Windows in the tray; Windows proxy exceptions. |
| Subscriptions | Update, rename or remove each one; update automatically every 6, 12 or 24 hours; download through the connection when the provider is blocked. |
| Local ports | SOCKS5 (default 10880) and HTTP (default 10881) ports that stay the same across switches; ask for a password; share with other devices on your network. |
| Testing | How many servers are tested at once, how long to wait, and the test address. |
| Engine | The pinned Xray version and its hash check, multiplexing, and log detail. |
| Help | Save a diagnostics report with addresses, names and IDs removed. |

## How it works

```mermaid
flowchart LR
    UI[TunRay window<br/>Tauri + React] -- named pipe --> D[tunrayd<br/>engine, per user]
    D --> X1[Xray<br/>App ports / Whole PC]
    D -- named pipe --> S[tunray-svc<br/>Windows service]
    S --> X2[Xray TUN<br/>VPN mode]
    X1 --> SRV((Your server))
    X2 --> SRV
```

The window talks to `tunrayd`, a small Rust engine that runs once per Windows
user. It keeps your servers, runs the pinned Xray build, checks every
connection with a real request, and restores the Windows proxy if anything
stops unexpectedly. VPN mode needs administrator rights, so a separate service
installed with the app runs Xray's TUN. It only accepts typed requests from
this PC and builds every Xray config itself.

TunRay makes network requests only to your servers, your subscription
addresses and the test address you choose (Google's `generate_204` by default).
Details are in [docs/how-it-works.md](docs/how-it-works.md).

## Building from source

Needs Rust (MSVC toolchain), Node 24 and WebView2. Put the pinned Xray build
and `wintun.dll` in `core/cores/26.11.9/` (see [`core/README.md`](core/README.md)).

```powershell
cd ui
```

```powershell
npm install
```

```powershell
npx tauri dev
```

`npx tauri build` writes the installer to
`ui/src-tauri/target/release/bundle/nsis/`. `npm run dev` opens the UI in a
browser with demo data.

## License

[GPL-3.0](LICENSE). TunRay bundles [Xray-core](https://github.com/XTLS/Xray-core)
(MPL-2.0) and [Wintun](https://www.wintun.net) (prebuilt binaries under the
Wintun license). Not affiliated with Project X or the authors of v2rayN or
NekoRay.
