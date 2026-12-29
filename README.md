<div align="center">

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
    <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
  </picture>
</p>

<h1>TunRay: an extremely fast Xray and OpenVPN client</h1>

<p>Popular clients like v2rayN take over a second to test your servers and cut your connection when you switch. TunRay is a lightweight client for Windows, Linux and macOS, written in Rust. It tests 20 servers in about a tenth of a second, switches in around 15&nbsp;ms, even mid-test, and works with VLESS, VMess, Trojan, Shadowsocks, Hysteria2, WireGuard, OpenVPN, SOCKS5 and HTTP proxies.</p>

[![CI](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml/badge.svg)](https://github.com/Mahan-Imanian/tunray/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mahan-Imanian/tunray/total?label=downloads&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/license-PolyForm%20Shield%201.0.0-3ec9be)](LICENSE)
![Windows, Linux and macOS](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS-1c1c1e)

[**Download**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[Website](https://mahan-imanian.github.io/tunray/) ·
[User guide](docs/user-guide.md) ·
[Troubleshooting](docs/troubleshooting.md) ·
[Changelog](CHANGELOG.md) ·
[Sponsor](https://github.com/sponsors/Mahan-Imanian) ·
[فارسی](README.fa.md) ·
[中文](README.zh-CN.md) ·
[Русский](README.ru.md)

<img src="docs/assets/demo.gif" alt="TunRay testing 20 local servers while the list ranks them by delay, then connecting to the fastest and switching to another while the list keeps its order" width="900">

</div>

> [!NOTE]
> You can use TunRay, read the code and change it. You can't use its code to build or improve a competing app. See the [licence](LICENSE) and the [code use policy](AI_USAGE_POLICY.md).

## Table of Contents

- [Why TunRay?](#why-tunray)
- [Benchmarks](#benchmarks)
- [Installation](#installation)
- [Quick Start](#quick-start)
- [Features](#features)
- [Supported Protocols](#supported-protocols)
- [Screenshots](#screenshots)
- [How TunRay Works](#how-tunray-works)
- [FAQ](#faq)
- [Known Limitations](#known-limitations)
- [Building from Source](#building-from-source)
- [Contributing](#contributing)
- [Support TunRay](#support-tunray)
- [License](#license)

## Why TunRay?

- **Finds your fastest server in a blink.** Twenty servers tested in about a
  tenth of a second, up to 28 times faster than v2rayN.
- **Switches before you notice.** Changing servers drops the connection for
  around 15 milliseconds. In v2rayN it's about three quarters of a second.
- **Does several things at once.** Keep browsing while every server is tested,
  test another group beside it, switch in the middle of a test and change
  rules without reconnecting.
  Switching during a full test still drops the connection for only about 15 ms.
- **Bring your servers along.** Import everything from v2rayN, NekoRay or
  Throne in a few clicks. Those apps stay exactly as they were.
- **Easy from the first minute.** Tests show live progress and stop whenever you
  like. The list ranks itself fastest first, and Ctrl K finds any server or
  command. The app comes in English, Persian, Chinese and Russian.
- **Shows which servers really work.** Each one is checked with a real
  request and a little data each way, so a server that's blocked or stalled
  where you are shows up as failed before you pick it. Results are kept for
  each network you use.
- **Rules that apply right away.** Send a site or a whole app direct, through
  the server, or block it. The change takes effect while you're connected,
  even in tabs you already have open.
- **Banking just works.** One click lets your bank, tax and government sites
  see your real connection. Iranian sites have a ready-made preset.
- **Xray and OpenVPN together.** Add your `.ovpn` files next to your other
  links and use the same rules on both.
- **Stays connected.** When a server stops answering, it tests its whole
  group at once and moves to the fastest that answers, and only to another
  group when none of them does, without
  closing the local ports or VPN adapter your apps use. If it had to leave
  the group, it goes back once the group answers again. After sleep or a Wi-Fi change it
  reconnects on its own.
- **Private by default.** No account and no tracking, and every update is
  signed.

## Benchmarks

<p align="center">
  <img src="docs/assets/benchmark.svg" alt="Bar chart. Testing 20 servers: TunRay 81 to 120 ms, Throne 1.4.6 268 to 288 ms, v2rayN 8.0.2 1,399 to 2,266 ms. Offline while switching: TunRay 12 to 18 ms, Throne 216 to 249 ms, v2rayN 740 to 778 ms." width="820">
</p>

<p align="center"><sub>Same Windows 11 PC, same 20 servers, 3 to 6 runs each with TunRay 0.2.6. Lower is better.</sub></p>

Want to check it yourself? [docs/benchmark.md](docs/benchmark.md) explains
how it was measured, and [benchmarks/](benchmarks/) has everything you need
to run it on your own PC.

## Installation

| Your device | Download | Good to know |
|---|---|---|
| **Windows 10 or 11**, 64-bit | [`TunRay_0.2.11_x64-setup.exe`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.2.11/TunRay_0.2.11_x64-setup.exe) | **The installer.** Most people want this one. Installs for all users, asks for administrator rights once, and sets up the small service VPN mode needs. |
| **Windows**, without installing | [`TunRay_0.2.11_x64-portable.zip`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.2.11/TunRay_0.2.11_x64-portable.zip) | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. |
| **Linux** (beta) | Coming in the next release | A deb for Debian and Ubuntu and an rpm for Fedora and openSUSE, both for x86_64 and arm64. |
| **Linux**, without installing (beta) | Coming in the next release | An AppImage for x86_64 and arm64. App ports and Whole PC work, but VPN mode and OpenVPN need the deb or rpm. |
| **macOS 13.3 or later** (beta) | Coming in the next release | One app for Apple silicon and Intel. |
| **Android 7.0 or later** | [Build it yourself](docs/android.md) | Not in a release yet. |

Every version is on the [**Releases**](https://github.com/Mahan-Imanian/tunray/releases/latest) page.
To check a download, compare its hash in PowerShell with
[`SHA256SUMS.txt`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.2.11/SHA256SUMS.txt):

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

**Requirements on Windows:** Windows 10 or 11, 64-bit, and Microsoft Edge WebView2.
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

### Android

The Android app runs the same engine and the same Xray. It isn't in a release
yet, so for now you [build it yourself](docs/android.md). It needs Android 7.0
or later, and one APK works on every phone. Home shows the countries of your
servers on a map, with the delay of the fastest one in each.

### Linux

The Linux app has the same three modes, kill switch and OpenVPN support as the
Windows one. It's a beta. It needs systemd, WebKitGTK 4.1 and glibc 2.35 or
later, so Ubuntu 22.04 is the oldest Ubuntu that works.
[TunRay for Linux](docs/linux.md) has the details.

### macOS

There is one app for Apple silicon and Intel, for macOS 13.3 or
later. It's a beta. It isn't signed with an Apple Developer ID, so macOS stops it
the first time: open **System Settings › Privacy & Security** and choose **Open
Anyway**. [TunRay for macOS](docs/macos.md) has the details.

## Quick Start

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

| | Windows | Linux (beta) | macOS (beta) | Android |
|---|:---:|:---:|:---:|:---:|
| VPN for every app | ✓ | ✓ ¹ | ✓ | ✓ |
| Whole PC, through the system proxy | ✓ | GNOME, KDE | ✓ | – |
| Local SOCKS5 and HTTP ports | ✓ | ✓ | ✓ | ✓ |
| Can block traffic if the VPN drops | ✓ | ✓ ¹ | ✓ | ✓ |
| Cloudflare WARP | ✓ | ✓ | ✓ | ✓ |
| Splitting the TLS hello | ✓ | ✓ | ✓ | ✓ |
| Decoy | ✓ | ✓ | – | – |
| OpenVPN servers | ✓ | ✓ ¹ | ✓ | – |
| Updates from inside the app | ✓ | Untested | Untested | – |

<sub>¹ With the deb or rpm. The AppImage has no VPN mode.</sub>

The list below describes the Windows app. The pages for [Linux](docs/linux.md),
[macOS](docs/macos.md) and [Android](docs/android.md) say what differs there.

**Testing**
- Real-delay tests through Xray, in parallel, with live progress and a Stop
  button. The list re-ranks itself fastest first as results arrive.
- Delay measured over an open connection, the way v2rayN measures it, so the
  numbers compare.
- With another VPN connected, tests go around it; servers that only answer
  through it are tagged **via VPN**.
- **Clean up** removes servers that failed, by hand or after every test.
- A server is only marked failed if a second, calmer try fails too.
- Each server that answers also downloads 64 KB and uploads 32 KB, so one
  whose data stops after the first few packets fails the test. On by default.
- Results are kept per network: on another network the list shows what was
  last measured there.
- OpenVPN servers are tested with a ping: the time the server takes to answer
  an OpenVPN hello, shown as **Online** with that ping. The ping stays after
  you connect.
- A download speed test for the servers you pick, all working servers of a
  group with one click, or the connection in use, so a server that answers but
  is throttled stands out (#16, #21). It downloads 1 to 10 MB from Cloudflare's speed test, or an address
  you set, one server at a time, and only when you run it. Results show in a
  **Speed** column you can sort.
- **Check services** in the details panel opens Telegram, YouTube, Instagram
  and ChatGPT through one server and says which open, which refuse the
  server's country, and which don't open. Only when you click it.
- A retest in the background every 15, 30 or 60 minutes while you're
  connected, on by default every 15 minutes. It tests the live server's group, at most 200 servers and
  4 at a time. If you also turn on **Move to a much faster server**, TunRay
  switches when another server answered at least twice as fast and 150 ms
  sooner, at most once every 10 minutes.

**Connecting**
- Three modes: **VPN** (every app, through a virtual adapter and a Windows
  service, with DNS answered through the server), **Whole PC** (the Windows
  proxy, put back on disconnect, on the next start after a crash, and at your
  next sign-in if Windows shut down while it was on) and **App ports** (local
  SOCKS5 and HTTP ports, password-protected by default).
- Switching on the same local ports, so apps pointed at them carry on.
  Servers keep their place in the list when you connect or switch.
- A connect can be cancelled at any point: **Connect** turns into **Cancel**
  while it runs, and the connection stops at once.
- Automatic recovery after sleep, network changes and missed checks.
- You decide where it may switch to by itself: any country, the same country or
  only the ones you list, countries it must never use, and which groups. It
  never moves you to a server that shows your own country unless you allow it.
- When the server TunRay picked for you doesn't answer, it tests the others and
  connects to the next one that works. A server you pick yourself is never
  replaced.
- Live download and upload speed and the data used since you connected, on
  the Overview, and optionally in the tray tooltip. TunRay counts it on this
  PC from Xray, so nothing extra leaves your computer.
- An optional kill switch for VPN mode. If VPN mode drops, apps stay offline
  until it reconnects or you disconnect, and TunRay keeps trying to reconnect.
  Your local network can stay reachable, and the block ends if the TunRay
  service stops.
  To test one server on your own internet, you can let only that server
  through for 10 minutes.
- When a connect fails because of something on this PC, such as a taken port,
  a firewall or a stopped service, the message says what happened and what to
  do next.
- A Windows notification when it connects, switches or drops while the window
  is out of sight, and a tray icon that's in colour only while you're
  protected.
- A tray menu in your language that connects or disconnects, connects to a
  recent or fast server, and switches the mode.
- The window opens where you left it and at the same size. If that place is
  gone, for example after unplugging a monitor, it opens centred.
- Optional global shortcuts that connect or disconnect and show the window,
  even while TunRay is in the tray.

**Censored networks**
- **Cloudflare WARP, set up with one button.** No servers of your own needed.
  TunRay tries many WARP addresses, ports and site names over WireGuard, HTTP/2
  and HTTP/3 on your internet, checks the best ones with real data and adds
  them to your list. WARP changes your IP address but not the country sites
  see. **New IP** swaps it for another one when a site has blocked or limited
  yours. It keeps working on its own: TunRay remembers what gets through on
  each network, and when WARP stops working it looks for a new way in the
  background, also on the ports and addresses that pass mobile filters. You
  can also pick the transport, address, port and SNI (such as `chatgpt.com`)
  by hand.
- **Entry server** for a subscription (the "previous proxy" of other apps):
  its servers are reached through another server, such as WARP, for
  providers that turn away addresses from your country.
- **Split the TLS hello**, off by default, in **Settings › Censorship**. The
  start of each TLS or REALITY connection over TCP goes out in small pieces,
  which helps where a filter reads the server name. Which packets, the piece
  size and the pause between pieces can be changed.
- **Stronger split for Cloudflare servers** (F&F), off by default, in the same section: two
  chained splits of the TLS hello, Go's own TLS (`unsafe`) and a fixed cipher
  list, the method reported working for Cloudflare-fronted servers on
  Irancell-type networks in Iran. Used for TLS servers over TCP whose link
  brings no splits of its own. A server that runs Xray's TLS itself may refuse
  it.
- **Finds a split that works on its own.** A TLS or REALITY server that fails
  a test is tried again as it is and with the split, TLS ones also with F&F and a decoy. What works is
  kept for that server on that network and used when it connects, shown as a
  **split**, **F&F** or **decoy** tag. On by default.
- **Decoy** for networks that block a server by its name, on Windows 10 (1703),
  Windows 11, Linux and macOS. The network sees a TLS hello for a site it allows, and the real
  connection follows. No driver or administrator rights, except on macOS, where it
  needs the service that VPN mode sets up. The method comes from
  patterniha and parsa222 (Decoy222 in PattN).
- **Find a clean Cloudflare address…** for servers reached through Cloudflare
  by their domain. TunRay tests the server at 96 random Cloudflare addresses,
  keeping its domain, and moves it to the one you pick from those that worked.
- WARP keys are asked for again with the TLS hello split, and with a decoy, when
  a direct request gets no answer, the way some networks in Iran block WARP's
  sign-up. The WARP search tries HTTP/2 with a decoy too.
- Links and Xray configs from PattN and Free-Configs keep their own splits
  (`fm`), cipher suites (`cs`), curves (`cp`) and the `unsafe` fingerprint.
- A default TLS fingerprint (Chrome, Firefox, Safari, Edge, random or Go's own
  TLS) for links that don't name one. Links that name one keep it.
- Hysteria2 port hopping. Links with a port list or range, like
  `:443,20000-30000` or `mport=`, change port every 30 seconds unless the link
  sets `hop-interval`.
- Servers with their own certificate whose links say `insecure=1`, which
  Xray no longer accepts, now say so when they fail. Right-click one and pick
  **Trust certificate…** to see the SHA-256 of the certificate it shows and
  trust it. TunRay then accepts that certificate and no other. Reading it
  connects only to that server.

**Servers and subscriptions**
- Share links, base64 lists, whole Clash (Mihomo), sing-box or Xray JSON
  configs, JSON subscriptions, subscription addresses, and QR codes in a
  screenshot or photo.
- OpenVPN `.ovpn` files, dropped on the window or opened (several at once),
  or pasted. They run in VPN mode through a bundled OpenVPN 2.6.23 and connect
  in about the time of OpenVPN's own handshake. When a server has several
  addresses, all are checked at once and the first to answer is used. The
  connecting line shows each step, and a server that never answers fails
  after about 18 seconds. Options that run programs, read or write files or take control
  of OpenVPN are removed and listed, and a username and password, where asked,
  are kept encrypted for your Windows account. A config that names separate
  certificate or key files (`ca ca.crt`) imports when you pick or drop those
  files together with it. TunRay puts them inline.
- Imports from v2rayN, NekoRay and Throne on the same PC, subscriptions
  included, without changing them.
- Share a server as a link or a QR code, one or many at once, from its
  right-click menu or the selection bar. Links and codes hold the server's
  password. **Edit link…** changes a server through its link, for example a
  new address or SNI, and keeps its name and group.
- Subscriptions update on demand (<kbd>Ctrl</kbd> <kbd>U</kbd>) or every few
  hours, trying every route at once so a blocked provider doesn't slow it
  down. When the provider sends them, TunRay shows traffic used, expiry and
  support links, and warns before either runs out. Each subscription can send
  its own User-Agent and keep only servers whose names match a pattern.
- For providers that limit the number of devices, a subscription can send a
  device id. Off until you turn it on.
- "Open in app" links from a provider's page (`hiddify://`, `clash://`,
  `sing-box://` and others) can be pasted like any other link.
- Search finds servers by country when their name has a flag or a country code.
- Sort the server list by delay, speed or name. Numbers in names count as numbers,
  so "Server 100" and "Server 20" land in the right order.
- Back up your servers, subscriptions, rules and settings to one file and
  restore it on another PC, adding to your list or replacing it. The file
  holds server passwords in plain text. OpenVPN passwords are left out.

**Rules and visibility**
- Send sites or whole apps direct, through the server, or block them. Pick an
  app from the ones running, shown with their icons and names, or browse for
  its `.exe`. Presets for Iranian, Chinese and Russian sites, including large
  ones on other domains, and a short ad block list. Rules work with OpenVPN servers too.
- Rule changes reach the running connection in well under 100 ms, without
  disconnecting you. Pages that are already open move to the new route at
  once.
- **Activity** lists every site your apps reached; one click makes any of them
  always direct, always proxied or blocked.
- When a connection fails, TunRay says whether your internet, your network or
  the server is the problem.

**Everyday**
- English, فارسی, 中文 and Русский, with a right-to-left layout for Persian.
- Light and dark themes. TunRay follows the Windows setting until you pick
  one in **Settings › General** or from <kbd>Ctrl</kbd> <kbd>K</kbd>.
- Animations you can turn off with **Reduce motion** in the same place.
- One search (<kbd>Ctrl</kbd> <kbd>K</kbd>) for servers, settings and commands, and full
  keyboard control:
  <kbd>Ctrl</kbd> <kbd>T</kbd> tests, <kbd>Ctrl</kbd> <kbd>A</kbd> selects,
  <kbd>Enter</kbd> connects, <kbd>F2</kbd> renames, <kbd>Del</kbd> removes.
- Diagnostics reports with server names, addresses, IDs and IP addresses
  removed, safe to share.
- Keeps itself up to date: new versions download in the background and are
  checked against TunRay's signature, and one click restarts into them and
  reconnects you.

## Supported Protocols

| Protocol | Transports | Security |
|---|---|---|
| VLESS (with Vision flow) | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, REALITY |
| VMess | TCP, WebSocket, gRPC, XHTTP, HTTPUpgrade, mKCP | TLS, none |
| Trojan | TCP, WebSocket, gRPC | TLS, REALITY |
| Shadowsocks | TCP | none |
| Hysteria2 | QUIC, with salamander or gecko obfuscation and port hopping | TLS |
| WireGuard | UDP | built in |
| OpenVPN (VPN mode only) | UDP, TCP | TLS |
| SOCKS5 | TCP | none, TLS |
| HTTP proxy (no UDP) | TCP | none, TLS |
| Cloudflare WARP over MASQUE | HTTP/2 over TCP, HTTP/3 over QUIC | TLS, any SNI |
| Cloudflare WARP over WireGuard | UDP | built in |

Links: `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://` (and
`hy2://`), `wireguard://`, `socks://` (and `socks5://`). HTTP proxies come
from Clash, sing-box and Xray configs only, since an `http://` address is a
subscription. Subscriptions: plain or base64 link lists, as served by most
providers and panels such as 3x-ui and Marzban, and Xray JSON lists. Links that pin
the server certificate (`pcs`, `vcn`) or use Encrypted Client Hello (`ech`)
pass those settings to Xray. OpenVPN: client `.ovpn` configs with `dev tun`,
with their certificates and keys inline or picked together with the file.

## Screenshots

| Servers after a test | Overview while connected |
|---|---|
| ![The server list after a test, sorted by delay, connected to the fastest server](docs/screenshots/servers.png)<br><sub>Fastest first, with failed servers marked.</sub> | ![The overview page with the route, server counts, top sites and local ports](docs/screenshots/overview.png)<br><sub>Your route, top sites and local ports in one place.</sub> |
| **Add servers** | **Server menu** |
| ![The Add servers window, recognising three pasted example links](docs/screenshots/add.png)<br><sub>Paste links and TunRay recognises them.</sub> | ![The right-click menu on a server](docs/screenshots/menu.png)<br><sub>Switch, test, rename or remove with a right-click.</sub> |
| **Activity** | **Rules** |
| ![Every site reached this session, with its route and the rule that matched](docs/screenshots/activity.png)<br><sub>Every site, the route it took and the rule that sent it.</sub> | ![The rules page with a site rule, a Telegram app rule and the Iranian sites preset, with the app picker open](docs/screenshots/rules.png)<br><sub>Pick an app or a site, or use a preset.</sub> |
| **Settings** | **Persian, right to left** |
| ![Settings showing subscriptions and local ports](docs/screenshots/settings.png)<br><sub>Subscriptions and local ports.</sub> | ![The server list in Persian](docs/screenshots/persian.png)<br><sub>The whole layout is mirrored.</sub> |

All from the real app. The demo and the Rules page use the local test servers
from [benchmarks/](benchmarks/), and the other screenshots use public test
servers renamed for clarity.

## How TunRay Works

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
import your servers from either app. TunRay runs on Windows, Linux and macOS, with
an Android app on the way, and focuses on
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
adapter (Windscribe's does) blocks it. When VPN mode then fails on this PC,
the message names that VPN. Turn its firewall or kill switch off or disconnect
it to use VPN mode, or keep it and use App ports or Whole PC.

**Where are my servers stored?**
In `%LOCALAPPDATA%\app.tunray.desktop\`. Nothing is uploaded.

More answers are in [Troubleshooting](docs/troubleshooting.md).

## Known Limitations

- The Android app has been run on Android 9 and Android 13 virtual machines, not
  on a phone yet. It has no OpenVPN and doesn't update itself. See
  [TunRay for Android](docs/android.md).
- The Linux app has been run on Ubuntu 22.04, Ubuntu 26.04 and Fedora 44 virtual
  machines, with test servers. VPN mode on arm64 is untested. See
  [TunRay for Linux](docs/linux.md).
- The Mac app has only been run on GitHub's test machines with macOS 15, not in
  daily use. See [TunRay for macOS](docs/macos.md).
- VPN mode has been run live on one Windows 10 PC and one Windows 11 PC so
  far. It's unavailable if TunRay is installed outside Program Files.
- With an Xray server, VPN mode looks names up through the server, over TCP
  to `8.8.8.8` and over HTTPS from `dns.google` at once. This setup hasn't been run live yet. A
  server that carries web traffic but not these lookups fails in VPN mode, and
  while VPN mode is on its test fails too, though it may still work in App
  ports and Whole PC. The lookups to `8.8.8.8` are plain DNS after the server.
- The kill switch hasn't been run live on a Windows PC yet. On Windows, while it
  blocks and the local network is allowed, name lookups can still go to your
  router, which passes them on to your provider. It works in VPN mode only,
  and not while another VPN is connected. It lets TunRay's own Xray and
  OpenVPN through, so tests and reconnects work while it blocks. That also
  means some UDP that Xray sends direct while connected can still leave
  outside the tunnel (Xray issue #7533).
- Splitting the TLS hello and Hysteria2 port hopping were checked against
  Xray and local test servers, not against a real filter yet. Port hopping
  only works if the server accepts every port in the link's range.
- Decoys passed against a filter built for testing, on Windows 11 and on Ubuntu
  22.04. On macOS 15 they connected to Cloudflare from GitHub's test machines,
  with no filter in the way. They haven't been tried on a real filtered network
  or over Wi-Fi yet.
- **Trust certificate** works for servers over TCP. Hysteria2 links with
  `insecure=1` need a new link with `pinSHA256` or `pcs` from your provider.
- OpenVPN servers can only have their download speed tested while you're
  connected to them, since they run in VPN mode only.
- Live speed isn't counted for OpenVPN servers, and in VPN mode it needs the
  TunRay service from this version. It hasn't been checked live in VPN mode
  yet.
- The background retest doesn't check whether your network is metered, so it
  also runs on a mobile hotspot. Each run uses a little data.
- OpenVPN servers work in VPN mode only, and only client configs with
  `dev tun`. Separate certificate and key files must be picked together with
  the `.ovpn` file and named in it without a folder, up to 64 KB each.
  Credential files for `http-proxy` or `socks-proxy` aren't read. Another VPN
  whose firewall or kill switch is on (Windscribe's, for one) blocks OpenVPN
  in VPN mode, as it does Xray. If another VPN blocks Xray's adapter, OpenVPN
  runs on its own, without rules.
- If VPN mode's adapter can't get IPv6 on a PC, VPN mode runs without IPv6
  until the TunRay service restarts, and sites with only IPv6 addresses can't
  be reached then.
  This fallback hasn't been run live yet.
- After a rule change, IPv6 and QUIC connections keep their old route until
  they close. Without the installed service (the portable build), open
  connections keep their old route until they reconnect.
- Whole PC mode only carries TCP from apps that follow the Windows proxy.
  WebRTC, calls and most games go out directly, and Microsoft Store apps can't
  use it without a loopback exemption. Use VPN mode for those.
- Newer NekoBox builds keep their profiles in a database TunRay can't read.
  Paste their share links instead.
- OpenVPN servers and HTTP proxies can't be shared as a link or edited
  through one. A server from a subscription that you edit goes back to the
  provider's version at the next update.
- HTTP proxies carry TCP only, so calls, games and other UDP apps don't work
  through them. From an Xray config, a chain through another server
  (`dialerProxy`) isn't kept, and the server is dialled directly. A TLS
  fragment done by a chained `freedom` outbound isn't kept either. Turn on
  **Split the TLS hello** instead. A fragment mask on the server's own
  outbound is kept.
  SOCKS and HTTP proxies over WebSocket or another transport are skipped.
- The translations haven't been reviewed by native speakers yet. Server names
  and engine messages stay in English.

## Building from Source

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
subscription addresses or keys into issues: **Settings › Engine › Save report**
writes a diagnostics file with those removed. Security problems go through
[private reporting](https://github.com/Mahan-Imanian/tunray/security/advisories/new)
(see [SECURITY.md](SECURITY.md)).

## Support TunRay

TunRay is free to use. If it helps you, you can support its development through
[GitHub Sponsors](https://github.com/sponsors/Mahan-Imanian) or
[Buy Me a Coffee](https://buymeacoffee.com/mahan.imanian).

## Credits

TunRay is built on [Xray-core](https://github.com/XTLS/Xray-core) (MPL-2.0),
[Wintun](https://www.wintun.net), [OpenVPN](https://openvpn.net/community/)
(GPLv2, shipped as a separate program; see
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)) and [Tauri](https://tauri.app). Flag emoji use
the Twemoji Country Flags font, with artwork from
[Twemoji](https://github.com/twitter/twemoji) (CC-BY 4.0), changed to show Iran's flag as three plain stripes. Not affiliated with
Project X or the authors of v2rayN or NekoRay.

## Code Signing Policy

The installer isn't code-signed yet. This section will name the certificate
once there is one.

- Author, reviewer and release approver:
  [Mahan-Imanian](https://github.com/Mahan-Imanian). Pull requests from anyone
  else are reviewed before they merge, and every release is approved by hand.
- Privacy: TunRay doesn't send information to any system you didn't add,
  apart from the connection checks and VPN-mode DNS described in
  [Your data](docs/user-guide.md#your-data), server name lookups over HTTPS
  from Cloudflare or Google while the kill switch is on, a lookup of a
  subscription's name there when Windows can't find it, a download from
  Cloudflare's speed test (`speed.cloudflare.com`, or the address you set in
  Settings › Testing) when you run a speed test, 64 KB down and 32 KB up there through each server a real
  test reaches unless **Check that data flows** is off, Cloudflare addresses
  through a server when you run **Find a clean Cloudflare address**, Telegram, YouTube,
  Instagram and OpenAI through a server only when you click **Check services**, WARP keys and up to
  about 10 MB of test data to Cloudflare only when you set up WARP, a look through your server at the IP address
  sites see, on Cloudflare's `1.1.1.1` after each connect and in tests when a switching rule needs the country, your own country from the same address
  while no VPN is on, and a check for new versions on
  GitHub when it opens and every 6 hours, which you can turn off. It has no accounts or telemetry.
  Live speeds come from counters Xray serves on 127.0.0.1 only. Any program on
  this PC, under any account, could read those counters, also in VPN mode,
  where that Xray runs as the TunRay service.
  A backup you save holds your servers' passwords in plain text and stays
  where you save it. TunRay never sends it anywhere.

## License

TunRay is source available under the [PolyForm Shield License 1.0.0](LICENSE).
You can use it, read the code, build it and change it, at home or at work. What
the licence doesn't allow is using TunRay's code to offer a product that
competes with it, free or paid, such as a renamed copy of the app.

Versions up to and including 0.2.4 were released under GPL-3.0, and those
releases stay under GPL-3.0. Bundled components keep their own licences, listed
in [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

The [code use policy](AI_USAGE_POLICY.md) explains the licence for people and
AI tools, including what is fine when working on TunRay itself.
