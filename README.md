<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
  <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
</picture>

**Lightning-fast Xray and OpenVPN for Windows. Tests in milliseconds, switches 40× faster than v2rayN.**

A Rust engine for the servers you already have. Paste a share link, a
subscription or a QR code, or drop an `.ovpn` file. TunRay tests every server
for real from where you are, connects through the one that works, and keeps
you connected when the network changes. Sites you choose, like your bank, skip
the VPN with one click.

[![CI](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml/badge.svg)](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mahan-Imanian/tunray/total?label=downloads&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/license-PolyForm%20Shield%201.0.0-3ec9be)](LICENSE)
![Windows 10 and 11](https://img.shields.io/badge/Windows-10%20%7C%2011-1c1c1e?logo=windows)

[**Download**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[Website](https://mahan-imanian.github.io/tunray/) ·
[User guide](docs/user-guide.md) ·
[Troubleshooting](docs/troubleshooting.md) ·
[Changelog](CHANGELOG.md) ·
[فارسی](README.fa.md) ·
[中文](README.zh-CN.md) ·
[Русский](README.ru.md)

<img src="docs/assets/demo.gif" alt="TunRay testing 20 local servers while the list ranks them by delay, then connecting to the fastest and switching to another while the list keeps its order" width="900">

</div>

## Speed, measured

TunRay's engine is written in Rust and keeps Xray warm before you click, so
testing, connecting and switching take milliseconds. Measured on one Windows 11
PC against 20 local servers, so the internet stays out of the result:

| | TunRay | v2rayN 8.0.2 | Throne 1.4.6 |
|---|---|---|---|
| Test 20 servers | **81–120 ms** | 1,399–2,266 ms | 268–288 ms |
| No-connection gap while switching | **12–18 ms** | 740–778 ms | 216–249 ms |
| Connect, to the first request through | **17–69 ms** | not measured | 254–273 ms |

That's 12 to 28 times faster testing than v2rayN, and a switching gap 40 to 65
times shorter. Each range covers 3 to 6 runs of TunRay 0.2.6. The method is in
[docs/benchmark.md](docs/benchmark.md), and [benchmarks/](benchmarks/) has the
scripts to repeat it on your own PC.

## What sets it apart

- **Rules apply live, even to pages already open.** Change a rule while
  connected and it reaches the running connection in well under a tenth of a
  second, without a reconnect. TunRay also resets the connections the change
  moves, so a tab that's already open switches route straight away instead of
  waiting to reconnect.
- **Rules for whole apps.** Send Telegram through the server, a game direct, or
  block an app outright. Pick it from the apps running now, shown with their
  own icons and names, or browse for any `.exe`.
- **Xray and OpenVPN in one client.** Drop an `.ovpn` file next to your VLESS
  and Hysteria2 links. In VPN mode Xray sits in front of OpenVPN, so your rules
  and direct sites work on OpenVPN servers too.
- **"Protected" means proven.** TunRay only says you're protected once a real
  request has gone through the server. A switch proves the new server before it
  moves you, and a switch that fails leaves you where you were.
- **Your bank sees you, not your VPN.** Pick any site in Activity and choose
  **Always direct**. A built-in preset does it for .ir sites and large Iranian
  sites such as Digikala and Aparat, in every mode.
- **It heals itself.** After sleep, a network change or missed checks it
  reconnects, then moves to the fastest working server without dropping you
  first.
- **It tells you what broke.** When a connection fails, TunRay checks whether
  it's your internet, your network or the server, and says which.
- **Honest results next to another VPN.** Tests go out through your real
  network adapter, and servers that only answer through the other VPN are
  marked, so you know what works on your own connection.
- **Cancel and Disconnect are instant.** Stop a connect halfway and it stops at
  once, in every mode.
- **Bring your servers with you.** It reads your v2rayN, NekoRay and Throne
  servers and subscriptions on the same PC, and changes nothing in those apps.
- **Locked down by design.** `.ovpn` options that could run programs or touch
  files are stripped on import. The VPN service only takes typed requests from
  this PC and builds every Xray config itself. Bundled cores are checked against
  pinned hashes, updates against TunRay's own signing key, and every release
  carries a signed build attestation.
- **Nothing leaves your PC.** No accounts and no telemetry. The only request of
  its own is a check for new versions on GitHub, which you can turn off.

## Download

| File | What it is |
|---|---|
| `TunRay_<version>_x64-setup.exe` | **The installer.** Most people want this one. Installs for all users, asks for administrator rights once, and sets up the small service VPN mode needs. |
| `TunRay_<version>_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. |
| `SHA256SUMS.txt` | Checksums for both. |

Get them from [**Releases**](https://github.com/Mahan-Imanian/tunray/releases/latest),
then check the download in PowerShell against `SHA256SUMS.txt`:

```powershell
Get-FileHash .\TunRay_*_x64-setup.exe -Algorithm SHA256
```

Releases after 0.2.6 also carry a signed build attestation, which shows the
file was built by this repository's release workflow. With the
[GitHub CLI](https://cli.github.com/):

```powershell
gh attestation verify .\TunRay_*_x64-setup.exe -R Mahan-Imanian/tunray
```

In-app updates are checked against a signing key built into TunRay, and an
update that doesn't match it isn't installed.

Or install it with winget, which downloads the same installer from this page:

```powershell
winget install MahanImanian.TunRay
```

**Requirements:** Windows 10 or 11, 64-bit, and Microsoft Edge WebView2.
Keep the folder the installer suggests (Program Files): VPN mode only runs from there.
Windows 11 includes WebView2; on Windows 10 the installer adds it if it's
missing. Every change is built and tested on Windows Server 2022 and 2025,
which share their core with Windows 10 21H2 and Windows 11 24H2.

> [!NOTE]
> The installer isn't code-signed yet, so SmartScreen will probably say
> "Windows protected your PC". Choose **More info**, then **Run anyway**.
> Releases are built by [GitHub Actions](https://github.com/Mahan-Imanian/tunray/actions/workflows/release.yml)
> from the tagged source, and the bundled Xray and Wintun are checked against
> pinned SHA-256 hashes during the build. Only download TunRay from this
> repository's Releases page.

## Quick start

1. **Add servers.** Press <kbd>Ctrl</kbd> <kbd>V</kbd> anywhere to paste share
   links, a subscription address or a screenshot of a QR code, or press
   **Add servers** to bring them over from v2rayN, NekoRay or your phone.
2. **Test.** New servers are tested straight away; **Test all** runs it again.
   The fastest working ones rise to the top.
3. **Connect.** Double-click a server or press <kbd>Enter</kbd>. The sidebar
   shows the path from this PC through the server.
4. **Choose who uses it.** **VPN** covers every app, **Whole PC** sets the
   Windows proxy, and **Apps** leaves it to apps you point at the local ports.

The [user guide](docs/user-guide.md) covers every setting.

## Features

**Testing**
- Real-delay tests through Xray, in parallel, with live progress and a Stop
  button. The list re-ranks itself fastest first as results arrive.
- Delay measured over an open connection, the way v2rayN measures it, so the
  numbers compare.
- With another VPN connected, tests go around it; servers that only answer
  through it are tagged **via VPN**.
- **Clean up** removes servers that failed, by hand or after every test.
- A server is only marked failed if a second, calmer try fails too.
- OpenVPN servers are tested with a ping: the time the server takes to answer
  an OpenVPN hello, shown as **Online** with that ping. The ping stays after
  you connect.

**Connecting**
- Three modes: **VPN** (every app, through a virtual adapter and a Windows
  service, with DNS answered through the server), **Whole PC** (the Windows
  proxy, put back on disconnect and after a crash) and **App ports** (local
  SOCKS5 and HTTP ports, password-protected by default).
- Switching on the same local ports, so apps pointed at them carry on.
  Servers keep their place in the list when you connect or switch.
- A connect can be cancelled at any point: **Connect** turns into **Cancel**
  while it runs, and the connection stops at once.
- Automatic recovery after sleep, network changes and missed checks.
- A Windows notification when it connects, switches or drops while the window
  is out of sight, and a tray icon that's in colour only while you're
  protected.

**Servers and subscriptions**
- Share links, base64 lists, whole Clash (Mihomo) or sing-box configs,
  subscription addresses, and QR codes in a screenshot or photo.
- OpenVPN `.ovpn` files, dropped on the window or opened (several at once),
  or pasted. They run in VPN mode through a bundled OpenVPN 2.6.23 and connect
  in about the time of OpenVPN's own handshake. A server that never answers
  fails after about 8 seconds. Options that run programs, read or write files or take control
  of OpenVPN are removed and listed, and a username and password, where asked,
  are kept encrypted for your Windows account.
- Imports from v2rayN, NekoRay and Throne on the same PC, subscriptions
  included, without changing them.
- Subscriptions update on demand (<kbd>Ctrl</kbd> <kbd>U</kbd>) or every few
  hours, trying every route at once so a blocked provider doesn't slow it
  down. When the provider sends them, TunRay shows traffic used, expiry and
  support links, and warns before either runs out.

**Rules and visibility**
- Send sites or whole apps direct, through the server, or block them. Pick an
  app from the ones running, shown with their icons and names, or browse for
  its `.exe`. Presets for Iranian, Chinese and Russian sites and a short ad
  block list. Rules work with OpenVPN servers too.
- Rule changes reach the running connection in well under 100 ms, without
  disconnecting you. Pages that are already open move to the new route at
  once.
- **Activity** lists every site your apps reached; one click makes any of them
  always direct, always proxied or blocked.
- When a connection fails, TunRay says whether your internet, your network or
  the server is the problem.

**Everyday**
- English, فارسی, 中文 and Русский, with a right-to-left layout for Persian.
- A command palette (<kbd>Ctrl</kbd> <kbd>K</kbd>) and full keyboard control:
  <kbd>Ctrl</kbd> <kbd>T</kbd> tests, <kbd>Ctrl</kbd> <kbd>A</kbd> selects,
  <kbd>Enter</kbd> connects, <kbd>F2</kbd> renames, <kbd>Del</kbd> removes.
- Diagnostics reports with server names, addresses, IDs and IP addresses
  removed, safe to share.
- Keeps itself up to date: new versions download in the background and are
  checked against TunRay's signature, and one click restarts into them and
  reconnects you.

## Supported servers

| Protocol | Transports | Security |
|---|---|---|
| VLESS (with Vision flow) | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, REALITY |
| VMess | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, none |
| Trojan | TCP, WebSocket, gRPC | TLS, REALITY |
| Shadowsocks | TCP | none |
| Hysteria2 | QUIC, with salamander obfuscation | TLS |
| WireGuard | UDP | built in |
| OpenVPN (VPN mode only) | UDP, TCP | TLS |

Links: `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://` (and
`hy2://`), `wireguard://`. Subscriptions: plain or base64 link lists, as
served by most providers and panels such as 3x-ui and Marzban. Links that pin
the server certificate (`pcs`, `vcn`) or use Encrypted Client Hello (`ech`)
pass those settings to Xray. OpenVPN: client `.ovpn` configs with `dev tun`
and their certificates and keys inline.

## Screenshots

| Servers after a test | Overview while connected |
|---|---|
| ![The server list after a test, sorted by delay, connected to the fastest server](docs/screenshots/servers.png) | ![The overview page with the route, server counts, top sites and local ports](docs/screenshots/overview.png) |
| **Add servers** | **Server menu** |
| ![The Add servers window, recognising three pasted example links](docs/screenshots/add.png) | ![The right-click menu on a server](docs/screenshots/menu.png) |
| **Activity** | **Rules** |
| ![Every site reached this session, with its route and the rule that matched](docs/screenshots/activity.png) | ![The rules page with a site rule, a Telegram app rule and the Iranian sites preset, with the app picker open](docs/screenshots/rules.png) |
| **Settings** | **Persian, right to left** |
| ![Settings showing subscriptions and local ports](docs/screenshots/settings.png) | ![The server list in Persian](docs/screenshots/persian.png) |

All from the real app. The demo and the Rules page use the local test servers
from [benchmarks/](benchmarks/), and the other screenshots use public test
servers renamed for clarity.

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
user. It keeps your servers, runs a pinned Xray build, checks every connection
with a real request, and restores the Windows proxy if anything stops
unexpectedly. VPN mode needs administrator rights, so a separate service
installed with the app runs Xray's TUN. It only accepts typed requests from
this PC and builds every Xray config itself. Details, including every network
request TunRay makes, are in [How TunRay works](docs/how-it-works.md).

## FAQ

**Does TunRay come with servers?**
No. It connects through servers you already have: your own, or a provider's
links or subscription.

**How is it different from v2rayN or NekoRay?**
It uses the same Xray engine, so your links work as they are, and it can
import your servers from either app. TunRay is Windows only and focuses on
speed and staying connected: millisecond tests and switches, live rules, and
recovering on its own. The [comparison page](https://mahan-imanian.github.io/tunray/compare/)
sets out where each client is the better choice.

**Which mode should I use?**
VPN mode, the default, covers every app, including games and apps that ignore
proxy settings. Whole PC covers browsers and most apps without a virtual
adapter. App ports suits one or two apps you set up by hand.

**Why is the delay different from another app's?**
TunRay counts the faster of two requests over one open connection, as v2rayN
does. Apps that count only the first request also include setting up the
tunnel, which shows roughly three to four times more for the same server.

**Can it run next to another VPN?**
App ports and Whole PC can, and tests go around the other VPN so results match
your own connection. VPN mode tries too, through the other VPN or around it,
but a VPN whose firewall or kill switch only lets traffic out through its own
adapter (Windscribe's does) blocks it. TunRay then says so within seconds;
turn that firewall off or disconnect the other VPN to use VPN mode.

**Where are my servers stored?**
In `%LOCALAPPDATA%\app.tunray.desktop\`. Nothing is uploaded.

More answers are in [Troubleshooting](docs/troubleshooting.md).

## Known limitations

- VPN mode has been run live on one Windows 10 PC and one Windows 11 PC so
  far. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) aren't supported yet and
  are skipped on import.
- OpenVPN servers work in VPN mode only, and only client configs with
  `dev tun` and inline certificates and keys. Another VPN whose firewall or
  kill switch is on (Windscribe's, for one) blocks OpenVPN in VPN mode, as it
  does Xray. If another VPN blocks Xray's adapter, OpenVPN runs on its own,
  without rules.
- After a rule change, IPv6 and QUIC connections keep their old route until
  they close. Without the installed service (the portable build), open
  connections keep their old route until they reconnect.
- Newer NekoBox builds keep their profiles in a database TunRay can't read;
  paste their share links instead.
- The translations haven't been reviewed by native speakers yet. Server names
  and engine messages stay in English.

## Building from source

Needs Rust (MSVC toolchain), Node 24, WebView2, and Python 3 for reading the
OpenVPN installer. From the repository root:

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

`fetch-cores.ps1` downloads the pinned Xray, Wintun and OpenVPN and checks
their hashes. `npx tauri build` writes the installer to
`ui/src-tauri/target/release/bundle/nsis/`. Tests, checks and the project
layout are in [CONTRIBUTING.md](CONTRIBUTING.md).

## Contributing

Bug reports, fixes and translations are welcome. Please read
[CONTRIBUTING.md](CONTRIBUTING.md) first, and don't paste share links,
subscription addresses or keys into issues: **Settings › Help › Save report**
writes a diagnostics file with those removed. Security problems go through
[private reporting](https://github.com/Mahan-Imanian/tunray/security/advisories/new)
(see [SECURITY.md](SECURITY.md)).

## Credits

TunRay is built on [Xray-core](https://github.com/XTLS/Xray-core) (MPL-2.0),
[Wintun](https://www.wintun.net), [OpenVPN](https://openvpn.net/community/)
(GPLv2, shipped as a separate program; see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)) and [Tauri](https://tauri.app). Flag emoji use
the Twemoji Country Flags font, with artwork from
[Twemoji](https://github.com/twitter/twemoji) (CC-BY 4.0). Not affiliated with
Project X or the authors of v2rayN or NekoRay.

## Code signing policy

The installer isn't code-signed yet. This section will name the certificate
once there is one.

- Author, reviewer and release approver:
  [Mahan-Imanian](https://github.com/Mahan-Imanian). Pull requests from anyone
  else are reviewed before they merge, and every release is approved by hand.
- Privacy: TunRay doesn't send information to any system you didn't add,
  apart from the connection checks and VPN-mode DNS described in
  [Your data](docs/user-guide.md#your-data), and a check for new versions on
  GitHub when it opens and every 6 hours, which you can turn off. It has no accounts or telemetry.

## License

TunRay is source available under the [PolyForm Shield License 1.0.0](LICENSE).
You can use it, read the code, build it and change it, at home or at work. What
the licence doesn't allow is using TunRay's code to offer a product that
competes with it, free or paid, such as a renamed copy of the app.

Versions up to and including 0.2.4 were released under GPL-3.0, and those
releases stay under GPL-3.0. Bundled components keep their own licences, listed
in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
