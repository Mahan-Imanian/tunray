<div align="center">

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
    <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
  </picture>
</p>

<h1>TunRay: an extremely fast Xray and OpenVPN client</h1>

<p>Popular clients like v2rayN take over a second to test your servers and cut your connection when you switch. TunRay is written in Rust and runs on Windows, Linux, macOS and Android. It tests 20 servers in about a tenth of a second, switches in around 15&nbsp;ms, even mid-test, and works with VLESS, VMess, Trojan, Shadowsocks, Hysteria2, WireGuard and OpenVPN.</p>

[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mahan-Imanian/tunray/total?label=downloads&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/license-PolyForm%20Shield%201.0.0-3ec9be)](LICENSE)
![Windows, Linux, macOS and Android](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-1c1c1e)

[**Download**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[Website](https://mahan-imanian.github.io/tunray/) ·
[User guide](docs/user-guide.md) ·
[Troubleshooting](docs/troubleshooting.md) ·
[Changelog](CHANGELOG.md) ·
[Sponsor](https://github.com/sponsors/Mahan-Imanian) ·
[فارسی](README.fa.md) ·
[中文](README.zh-CN.md) ·
[Русский](README.ru.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.webp">
    <img src="docs/assets/hero-light.webp" alt="TunRay on a PC and on an Android phone. The PC shows twelve servers with their delays, connected to Frankfurt 1 in VPN mode. The phone shows the same kind of list on a map." width="900">
  </picture>
</p>

</div>

> [!NOTE]
> You can use TunRay, read the code and change it. You can't use its code to build or improve a competing app. See the [licence](LICENSE) and the [code use policy](AI_USAGE_POLICY.md).

## Why TunRay?

- **Finds your fastest server in a blink.** Twenty servers tested in about a
  tenth of a second, up to 28 times faster than v2rayN.
- **Switches before you notice.** Changing servers drops the connection for
  around 15 milliseconds, even in the middle of a full test. In v2rayN it's
  about three quarters of a second.
- **Shows which servers really work.** Each one is checked with a real request
  and a little data each way, so a blocked or stalled server shows up as failed
  before you pick it.
- **Finds another server for you.** When yours stops answering, TunRay tests its
  whole group at once and moves to the fastest that answers. Other groups come
  next.
- **Rules that apply right away.** Send a site or a whole app direct, through
  the server, or block it. Your bank can see your real connection while
  everything else uses the server.
- **Bring your servers along.** Import everything from v2rayN, NekoRay or Throne
  in a few clicks, and add your OpenVPN files next to them.
- **Private by default.** No account, no tracking and no ads.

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
| **Windows 10 or 11**, 64-bit | [`TunRay_0.3.1_x64-setup.exe`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-setup.exe) | **The installer.** Most people want this one. Installs for all users, asks for administrator rights once, and sets up the small service VPN mode needs. |
| **Windows**, without installing | [`TunRay_0.3.1_x64-portable.zip`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-portable.zip) | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. |
| **Windows on ARM** (beta) | [Installer](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-setup.exe) · [portable zip](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-portable.zip) | For PCs with an ARM64 processor, such as Snapdragon. |
| **Windows 10, 32-bit** (beta) | [Installer](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-setup.exe) · [portable zip](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-portable.zip) | Only for 32-bit Windows. On 64-bit Windows, use the x64 installer. |
| **Linux** (beta) | deb: [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.deb) · [arm64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64.deb)<br>rpm: [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.x86_64.rpm) · [arm64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.aarch64.rpm) | The deb is for Debian and Ubuntu, the rpm for Fedora and openSUSE. |
| **Linux**, without installing (beta) | AppImage: [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.AppImage) · [arm64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_aarch64.AppImage) | App ports and Whole PC work, but VPN mode and OpenVPN need the deb or rpm. |
| **macOS 13.3 or later** (beta) | [`TunRay_0.3.1_universal.dmg`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_universal.dmg) | One app for Apple silicon and Intel. |
| **Android 7.0 or later** (beta) | [`TunRay_0.3.1_android-universal.apk`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-universal.apk)<br>Smaller: [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-arm64.apk) · [ARMv7](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-armv7.apk) · [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86_64.apk) · [x86](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86.apk) | The universal file works on every phone and tablet. The smaller ones each fit one processor type, and update to the universal file. No OpenVPN servers. |

On Windows you can also use winget, which downloads the same installer:

```powershell
winget install MahanImanian.TunRay
```

> [!IMPORTANT]
> Only download TunRay from this repository's
> [Releases](https://github.com/Mahan-Imanian/tunray/releases/latest) page or
> with winget. The Windows installer isn't code-signed yet, so SmartScreen will
> probably say "Windows protected your PC". Choose **More info**, then **Run
> anyway**.

<details>
<summary><b>Windows: requirements</b></summary>

**Requirements on Windows:** Windows 10 or 11 and Microsoft Edge WebView2. The
x64 files are for Intel and AMD PCs with 64-bit Windows. ARM64 and 32-bit
Windows 10 have their own files, both in beta.
Keep the folder the installer suggests (Program Files): VPN mode only runs from there.
Windows 11 includes WebView2; on Windows 10 the installer adds it if it's
missing. Every change to the x64 version is built and tested on Windows Server 2022 and 2025,
which share their core with Windows 10 21H2 and Windows 11 24H2.

</details>

<details>
<summary><b>Linux: requirements</b></summary>

The Linux app has the same three modes, kill switch and OpenVPN support as the
Windows one. It's a beta. It needs systemd, WebKitGTK 4.1 and glibc 2.35 or
later, so Ubuntu 22.04 is the oldest Ubuntu that works.
[TunRay for Linux](docs/linux.md) has the details.

</details>

<details>
<summary><b>macOS: opening it the first time</b></summary>

There is one app for Apple silicon and Intel, for macOS 13.3 or
later. It's a beta. It isn't signed with an Apple Developer ID, so macOS stops it
the first time: open **System Settings › Privacy & Security** and choose **Open
Anyway**. [TunRay for macOS](docs/macos.md) has the details.

</details>

<details>
<summary><b>Android</b></summary>

The Android app runs the same engine and the same Xray, on Android 7.0 or later.
It's a beta. Android asks you to allow installs from the app you open the APK
with. Home shows the countries of your servers on a map, with the delay of the
fastest one in each. [TunRay for Android](docs/android.md) has the details.

</details>

<details>
<summary><b>Check that a download is genuine</b></summary>

To check a download, compare its hash in PowerShell with
[`SHA256SUMS.txt`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/SHA256SUMS.txt):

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

Releases are built by [GitHub Actions](https://github.com/Mahan-Imanian/tunray/actions/workflows/release.yml)
from the tagged source, and the bundled Xray and Wintun are checked against
pinned SHA-256 hashes during the build.

</details>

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

### See where your traffic goes

The overview shows the route from your PC through the server, how healthy the
connection is and the sites your apps reached. When something fails, TunRay says
whether your internet, your network or the server is the problem.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/overview-dark.webp">
    <img src="docs/assets/overview-light.webp" alt="The Overview page: connected from this PC through Frankfurt 1 to the internet, with the mode, the rules in use, the last health checks and twelve working servers." width="820">
  </picture>
</p>

### Choose what goes through the server

Send a site or a whole app direct, through the server, or block it. The change
applies while you're connected. Ready-made presets cover Iranian, Chinese and
Russian sites.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/rules-dark.webp">
    <img src="docs/assets/rules-light.webp" alt="The Rules page with four rules: a bank goes direct, Telegram goes through the proxy, an ad site is blocked and a local address range goes direct." width="820">
  </picture>
</p>

### Take it with you on Android

The Android app runs the same engine and the same Xray. Home puts your servers
on a map, with the delay of the fastest one in each country.

<div align="center">
<table>
  <tr>
    <td align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/assets/android-home-dark.png">
        <img src="docs/assets/android-home-light.png" alt="Home in TunRay for Android: a map with Germany in colour, connected to Frankfurt with 48 ms." width="270">
      </picture>
    </td>
    <td align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/assets/android-servers-dark.png">
        <img src="docs/assets/android-servers-light.png" alt="The Servers page in TunRay for Android: servers sorted by delay, from 48 ms up." width="270">
      </picture>
    </td>
  </tr>
  <tr>
    <td align="center"><sub>Your servers on a map</sub></td>
    <td align="center"><sub>Fastest first, one tap to connect</sub></td>
  </tr>
</table>
</div>

<p align="center"><sub>All pictures show sample data.</sub></p>

### And the rest

- **Know which servers really work.** Every test is a real request with a little
  data each way, so a server that answers and then stalls is marked failed.
- **Get through on filtered networks.** When a server fails a test, TunRay tries
  splitting the first message or showing the network a site it allows, and keeps
  what works.
- **Start without a server.** One button sets up free Cloudflare WARP, as long as
  your network lets TunRay get keys from Cloudflare. WARP changes your IP address
  but not the country sites see.
- **Stay connected.** When your server stops answering, TunRay moves to another
  one and keeps the local ports and VPN adapter your apps use. You choose which
  countries and groups it may use.
- **Stay covered.** An optional kill switch keeps apps offline while VPN mode
  reconnects.
- **Bring everything with you.** Paste links, a subscription, a QR code, an
  OpenVPN file or a whole Clash, sing-box or Xray config, or import from v2rayN,
  NekoRay and Throne on the same PC.

[Everything TunRay does](docs/features.md) has the full list.

### What works on each system

| | Windows | Linux (beta) | macOS (beta) | Android (beta) |
|---|:---:|:---:|:---:|:---:|
| VPN for every app | ✓ | ✓ ¹ | ✓ | ✓ |
| Whole PC, through the system proxy | ✓ | GNOME, KDE | ✓ | – |
| Local SOCKS5 and HTTP ports | ✓ | ✓ | ✓ | ✓ |
| Can block traffic if the VPN drops | ✓ | ✓ ¹ | ✓ | ✓ |
| Cloudflare WARP | ✓ | ✓ | ✓ | ✓ |
| Splitting the TLS hello | ✓ | ✓ | ✓ | ✓ |
| Decoy | ✓ | ✓ | ✓ ² | ✓ |
| OpenVPN servers | ✓ | ✓ ¹ | ✓ | – |
| Updates from inside the app | ✓ | deb, AppImage | Untested | Untested |

<sub>¹ With the deb or rpm. The AppImage has no VPN mode.<br>² Needs the service that VPN mode sets up.</sub>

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

<details>
<summary><b>Links, subscriptions and OpenVPN files it reads</b></summary>

Links: `vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://` (and
`hy2://`), `wireguard://`, `socks://` (and `socks5://`). HTTP proxies come
from Clash, sing-box and Xray configs only, since an `http://` address is a
subscription. Subscriptions: plain or base64 link lists, as served by most
providers and panels such as 3x-ui and Marzban, and Xray JSON lists. Links that pin
the server certificate (`pcs`, `vcn`) or use Encrypted Client Hello (`ech`)
pass those settings to Xray. OpenVPN: client `.ovpn` configs with `dev tun`,
with their certificates and keys inline or picked together with the file.

</details>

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

## Privacy

TunRay has no accounts, ads or telemetry. Your servers stay on your device. These
are the outside services it can contact besides your servers and subscriptions:

| Who | When | What for |
|---|---|---|
| The test address | In every test, and directly when a connection fails | To see whether a connection works |
| Cloudflare | After each connect, and in tests | To read the address and country sites see, and check that data flows |
| Cloudflare | When you set up WARP or run a speed test | Keys, and test data. If your network blocks the key request, TunRay sends it through one of your working servers. |
| Google and Cloudflare | In VPN mode, while the kill switch is on, and when a subscription's address can't be found | To look up names |
| Cloudflare, Google and Quad9 | Directly, when a connection fails | To tell whether your internet, your network or the server is the problem |
| Telegram, YouTube, Instagram, OpenAI | Only when you click **Check services** | To see whether they open |
| GitHub | When the app opens and every 6 hours | To look for a new version. You can turn it off. |

The [privacy page](https://mahan-imanian.github.io/tunray/privacy/) and
[How TunRay works](docs/how-it-works.md#network-requests) list every request. A
backup you save holds your servers' passwords in plain text, so keep it private.

## FAQ

**Does TunRay come with servers?**
No. It connects through servers you already have: your own, or a provider's
links or subscription.

**How is it different from v2rayN or NekoRay?**
It uses the same Xray engine, so your links work as they are, and it can
import your servers from either app. TunRay runs on Windows, Linux, macOS
and Android, and focuses on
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
your own connection. VPN mode first turns off a WireGuard tunnel that takes all
traffic, and on Linux also OpenVPN running as a service. If you start another
VPN later, TunRay disconnects and tells you, or keeps blocking if the kill switch
is on. Next to other VPNs it tries to go through them or around them, but a VPN whose firewall or kill switch only lets traffic out through its own
adapter (Windscribe's does) blocks it. When VPN mode then fails on this PC,
the message names that VPN. Turn its firewall or kill switch off or disconnect
it to use VPN mode, or keep it and use App ports or Whole PC.

**Where are my servers stored?**
In `%LOCALAPPDATA%\app.tunray.desktop\`. Nothing is uploaded.

More answers are in [Troubleshooting](docs/troubleshooting.md).

## Known Limitations

- **Linux, macOS and Android are young.** The Linux and Android apps have been run
  in virtual machines, and the Mac app on GitHub's test machines. None has had
  long daily use yet.
- **Windows on ARM and 32-bit Windows are in beta,** and nobody has used them day
  to day yet.
- **Filter workarounds are lightly tested.** Splits and decoys passed against test
  setups. They haven't been tried on a real filtered network yet.
- **The kill switch has been run live on Windows only in a virtual machine.** It
  works in VPN mode only.
- **OpenVPN works in VPN mode only,** with client configs that use `dev tun`.
- **The installer isn't code-signed yet,** so Windows shows a warning.
- **The translations** haven't been reviewed by native speakers.

[All known limitations](docs/limitations.md) has the details.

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
once there is one. The author, reviewer and release approver is
[Mahan-Imanian](https://github.com/Mahan-Imanian). Pull requests from anyone
else are reviewed before they merge, and every release is approved by hand.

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
