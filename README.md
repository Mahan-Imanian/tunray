<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
  <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
</picture>

**A fast Xray client for Windows.** TunRay connects through your own VLESS
servers with REALITY or XHTTP, and through WebSocket, gRPC, Trojan,
Shadowsocks and VMess servers too. Paste a link or a subscription, test every
server for real, and connect with one click.

[![CI](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml/badge.svg)](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mahan-Imanian/tunray/total?label=downloads&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: GPL-3.0](https://img.shields.io/github/license/Mahan-Imanian/tunray?color=3ec9be)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-1c1c1e?logo=windows)

[**Download**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[How it works](docs/how-it-works.md) ·
[FAQ](#faq) ·
[Contributing](CONTRIBUTING.md) ·
[Changelog](CHANGELOG.md)

<img src="docs/assets/demo.gif" alt="TunRay testing two servers, connecting to one and switching to the other with a double-click" width="900">

</div>

## What it does

You bring the servers. TunRay finds the ones that actually work from where
you are, connects through the one you pick, and keeps the connection up when
your network changes.

- **Real tests.** Every server is tested with a real request through Xray, not
  just a TCP ping, so a server that's blocked on your network shows as failed.
  Tests run in parallel with live progress and can be stopped, and the list
  re-ranks itself fastest first as results come in. Delay is measured like
  v2rayN measures it, over an open connection, so the numbers compare. New
  servers are tested as soon as they're added. Servers that fail can be
  removed in one click, or automatically after each test.
- **Connect only when it works.** TunRay says "Protected" only after a real
  request has gone through the server.
- **Switch without breaking anything.** Double-click another server and
  TunRay proves it first, then moves over on the same local ports, so apps
  set to use them carry on. If the new server doesn't answer, you stay where
  you were and get one plain sentence saying why.
- **Three ways to use it.** App ports (only apps you point at the local SOCKS5
  and HTTP ports), Whole PC (the Windows proxy, put back on disconnect and
  after a crash) and VPN mode (every app, through a virtual adapter), which a
  new install starts in.
- **Subscriptions that stay current.** Update with <kbd>Ctrl</kbd> <kbd>U</kbd>
  or every 6, 12 or 24 hours, or any number of hours you set. Every download
  route is tried at once, so a blocked provider doesn't slow it down. Servers keep their test results across updates.
  When the provider sends them, TunRay shows its title, traffic used, expiry
  date and support link, and warns 3 days before expiry and at 90% of the
  traffic.
- **Recovers by itself.** After sleep, a network change or two missed checks,
  TunRay reconnects, then moves to the fastest working server, without
  dropping the current connection until a replacement answers.
- **Tells you without opening it.** A Windows notification says when it
  connects, switches or disconnects while the window is out of sight, and the
  tray icon is in colour only while you're protected.
- **Rules.** Send sites direct, through the proxy, or block them, with presets
  for Iranian, Chinese and Russian sites and a short ad block list. Activity
  shows every site your apps reached and turns any of them into a rule.
- **Imports from v2rayN and NekoRay** on the same PC without changing them,
  subscriptions included, and reads share links, base64 lists, whole Clash or
  sing-box configs, and QR codes in a screenshot or photo (open it, drop it in,
  or paste it). That's also how servers come over from a phone app such as
  v2rayNG, Hiddify or NekoBox. After an import TunRay shows the new servers
  and tests them.
- **Speaks English, فارسی, 中文 and Русский**, with a right-to-left layout for
  Persian.
- **Keyboard first.** <kbd>Ctrl</kbd> <kbd>K</kbd> opens a command palette for
  every action, and the server list works with arrows, <kbd>Enter</kbd>,
  <kbd>F2</kbd> and <kbd>Del</kbd>. <kbd>Ctrl</kbd> <kbd>T</kbd> tests the
  selected servers and <kbd>Ctrl</kbd> <kbd>A</kbd> selects every
  server shown, to test or remove them together.

It stays on your PC: no accounts, no telemetry, no update checks. When a
connection fails, TunRay checks the test address and `1.1.1.1` directly once,
so it can tell you whether your internet, your network or the server is the
problem.

## Screenshots

| Server list and server menu | Overview while connected |
|---|---|
| ![The server list with the right-click menu open on one server](docs/screenshots/menu.png) | ![The overview page with the route, health chart, top sites and local ports](docs/screenshots/overview.png) |
| **Activity** | **Rules** |
| ![Every site reached this session, with its route](docs/screenshots/activity.png) | ![The rules page with presets and a site check](docs/screenshots/rules.png) |
| **Local ports** | **Command palette** |
| ![Settings showing the local ports, password and sharing options](docs/screenshots/settings.png) | ![The Ctrl K command palette](docs/screenshots/palette.png) |
| **After a test** | **Persian, right to left** |
| ![The server list after a test, connected](docs/screenshots/servers.png) | ![The server list in Persian](docs/screenshots/persian.png) |

## Download

| File | What it is |
|---|---|
| `TunRay_<version>_x64-setup.exe` | The installer. Most people want this one. It installs for all users, asks for administrator rights once, and sets up the small service VPN mode needs. |
| `TunRay_<version>_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. |
| `SHA256SUMS.txt` | Checksums for both. |

Get them from [**Releases**](https://github.com/Mahan-Imanian/tunray/releases/latest).
To check a download in PowerShell:

```powershell
Get-FileHash .\TunRay_*_x64-setup.exe -Algorithm SHA256
```

The hash should match the line for that file in `SHA256SUMS.txt`.

### Requirements

- Windows 10 or Windows 11, 64-bit.
- Microsoft Edge WebView2. Windows 11 has it built in; on Windows 10 the
  installer downloads it if it's missing. The portable build needs it already
  installed.

Every change is built and tested on Windows Server 2022 and Windows Server
2025, which share their core with Windows 10 21H2 and Windows 11 24H2.

### About the "Windows protected your PC" warning

The installer isn't code-signed yet, so Windows SmartScreen will probably say
**"Windows protected your PC"** the first time. Choose **More info**, then
**Run anyway**.

- Only download TunRay from this repository's
  [Releases page](https://github.com/Mahan-Imanian/tunray/releases). Copies
  elsewhere could be modified.
- Releases are built by
  [GitHub Actions](https://github.com/Mahan-Imanian/tunray/actions/workflows/release.yml)
  from the tagged source, and the Xray and Wintun binaries inside are checked
  against pinned SHA-256 hashes during the build.

## Using it

1. Add servers: paste links or a QR code screenshot with <kbd>Ctrl</kbd>
   <kbd>V</kbd> anywhere, add a subscription address, or import from v2rayN or
   NekoRay.
2. Press **Test all**. Working servers show their delay.
3. Double-click a server, press <kbd>Enter</kbd>, or press **Connect** in the
   sidebar. The sidebar shows the path from this PC through the server.
4. Pick who uses the connection in the sidebar: **Apps**, **Whole PC** or
   **VPN**.

Right-click a server to connect, test, rename, copy its name, show only its
group or remove it.

### Settings

| Setting | What it does |
|---|---|
| Language | English, فارسی, 中文 or Русский. |
| Connection | App ports, Whole PC or VPN mode; automatic recovery; connect when the app opens (last or fastest server); start with Windows in the tray; Windows proxy exceptions. |
| Subscriptions | Update, rename or remove each one; update automatically every 6, 12 or 24 hours; download through the connection when the provider is blocked. |
| Local ports | SOCKS5 (default 10880) and HTTP (default 10881) ports that stay the same across switches; ask for a password; share with other devices on your network. |
| Testing | How many servers are tested at once, how long to wait, the test address, and removing servers that failed after each test. |
| Engine | The pinned Xray version and its hash check, multiplexing, and log detail. |
| Help | Save a diagnostics report with addresses, names and IDs removed. |

## Supported servers

| Protocol | Transports | Security |
|---|---|---|
| VLESS (with Vision flow) | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, REALITY |
| VMess | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, none |
| Trojan | TCP, WebSocket, gRPC | TLS, REALITY |
| Shadowsocks | TCP | none |
| Hysteria2 | QUIC, with salamander obfuscation | TLS |
| WireGuard | UDP | built in |

Links: `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://` (and
`hy2://`), `wireguard://`.
Subscriptions: plain or base64 link lists, as served by most providers and
panels such as 3x-ui and Marzban. You can also paste a whole Clash (Mihomo)
YAML or sing-box JSON config.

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
this PC and builds every Xray config itself. More in
[docs/how-it-works.md](docs/how-it-works.md).

## FAQ

**Does TunRay come with servers?**
No. It connects through servers you already have: your own, or from a
provider that gives you links or a subscription.

**How is it different from v2rayN or NekoRay?**
It uses the same Xray engine, so your links work as they are. TunRay focuses
on getting you connected fast: real tests by default, connecting only once a
request gets through, switching on the same ports, and recovering on its own.
It can import your servers from either app.

**Which mode should I use?**
VPN mode, the default, covers every app, including games and apps that
ignore proxy settings. Whole PC covers browsers and most apps without a
virtual adapter. App ports when only one or two apps should use the
connection.

**Why does TunRay show a different delay from another app?**
TunRay counts the faster of two requests over the same connection, as v2rayN
does, so the number reflects an open tunnel rather than the time to set one
up. Apps that count only the first request show roughly three to four times
more for the same server.

**Can it run next to another VPN?**
App ports and Whole PC can. While another VPN is connected, TunRay tests and
connects through your real network adapter, so results match your own
connection, and servers that only work through the other VPN are tagged
"via VPN". VPN mode refuses to start until the other VPN is off. The warning
clears by itself within a few seconds of disconnecting it; a VPN that's only
installed or running, not connected, isn't flagged.

**Where are my servers stored?**
In `%LOCALAPPDATA%\app.tunray.desktop\` on your PC. Nothing is uploaded.

**Can other devices use my connection?**
Turn on Settings › Local ports › Share with other devices, then point the
phone or PC at this PC's address and the HTTP or SOCKS5 port.

## Known limitations

- VPN mode has had one full live run through the service, on Windows 11
  only. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) aren't supported yet and
  are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read;
  paste their share links instead.
- The translations haven't been reviewed by native speakers yet. Server names
  and engine messages stay in English.

## Building from source

Needs Rust (MSVC toolchain), Node 24 and WebView2.

```powershell
./scripts/fetch-cores.ps1
```

```powershell
cd ui
```

```powershell
npm install
```

```powershell
npx tauri dev
```

`fetch-cores.ps1` downloads the pinned Xray and Wintun and checks their
hashes. `npx tauri build` writes the installer to
`ui/src-tauri/target/release/bundle/nsis/`. More in
[CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

TunRay is built on [Xray-core](https://github.com/XTLS/Xray-core) (MPL-2.0),
[Wintun](https://www.wintun.net) and [Tauri](https://tauri.app). Flag emoji use
the Twemoji Country Flags font, with artwork from
[Twemoji](https://github.com/twitter/twemoji) (CC-BY 4.0). Not
affiliated with Project X or the authors of v2rayN or NekoRay.

## License

[GPL-3.0](LICENSE).
