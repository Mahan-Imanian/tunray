TunRay 0.3.1 comes to Android, Linux and Mac. It finds working servers sooner and can reach servers your network blocks by name.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/hero-dark.webp">
    <img src="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/hero-light.webp" alt="TunRay 0.3.1 on a PC and on an Android phone, with sample data." width="900">
  </picture>
</p>

## Download

| System | Most people | Other files |
|---|---|---|
| **Windows** 10 and 11 | [**Installer, x64**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-setup.exe) | [Portable zip](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-portable.zip), without VPN mode |
| **Windows on ARM** (beta) | [**Installer, ARM64**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-setup.exe) | [Portable zip](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-portable.zip), without VPN mode |
| **Windows 10, 32-bit** (beta) | [**Installer, x86**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-setup.exe) | [Portable zip](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-portable.zip), without VPN mode |
| **Android** 7.0 or later (beta) | [**APK for every phone**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-universal.apk) | Smaller: [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-arm64.apk) · [ARMv7](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-armv7.apk) · [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86_64.apk) · [x86](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86.apk) |
| **macOS** 13.3 or later (beta) | [**DMG, Apple silicon and Intel**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_universal.dmg) | |
| **Debian and Ubuntu** (beta) | [**deb, x64**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.deb) | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64.deb) |
| **Fedora and openSUSE** (beta) | [**rpm, x64**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.x86_64.rpm) | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.aarch64.rpm) |
| **Other Linux** (beta) | [**AppImage, x64**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.AppImage), without VPN mode | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_aarch64.AppImage) |

x64 is the usual 64-bit Intel or AMD PC. Install help: [English](https://github.com/Mahan-Imanian/tunray#installation) · [فارسی](https://github.com/Mahan-Imanian/tunray/blob/main/README.fa.md) · [Русский](https://github.com/Mahan-Imanian/tunray/blob/main/README.ru.md) · [简体中文](https://github.com/Mahan-Imanian/tunray/blob/main/README.zh-CN.md)

**Not sure which Android file?** Take the one for every phone. The smaller ones each fit one processor type, and their first update brings the full file.

**Already on Windows?** 0.2.1 and later offer this version themselves. After the update, TunRay keeps the mode you used last.

## What's new

- **A new way past name blocks.** When a TLS server fails a test, TunRay tries it again with a decoy: the network first sees a site it allows, then your real connection goes through. Servers that work this way get a **decoy** tag. The method comes from patterniha and parsa222 (Decoy222 in PattN).
- **Tests that catch throttled servers.** Each server that answers downloads 64 KB and uploads 32 KB, so one whose data stops after the first few packets fails.
- **Your connection comes back by itself.** When a server drops or TunRay crashes, it reconnects or moves to another server. With the kill switch on, traffic stays blocked while it tries. It gives up after 30 minutes without a connection.
- **A working server sooner.** When yours stops answering, TunRay tests its whole group at once and moves to the fastest that answers. You choose which countries and groups it may use in **Settings › Automatic switching**.
- **A way around for a single server.** When a server you added doesn't connect, send it through WARP or another server. Pick **Entry server** in its menu.
- **Ready when UDP stops working.** TunRay notices when a network stops letting UDP through and tries your TCP servers first.
- **Shorter waits for tests.** Servers that don't answer no longer hold up the ones that do, and several groups can be tested at the same time.
- **Android app (beta).** A map shows your servers by country, with the delay of the fastest one in each. It has WARP with a country choice, delay and speed tests, decoys and rules for each app.
- **Linux and Mac apps (beta).** The same window and engine as on Windows, with VPN mode, the kill switch, WARP and OpenVPN.
- **WARP looks after itself.** TunRay remembers what got through on each network, and looks for another way when WARP stops working. If your network blocks the request for WARP keys, it goes through one of your own working servers.
- **A new look on Windows, Linux and Mac.** Settings is on one page, servers you added can go into groups of your own, and you can select several at once.
- **See what a server is good for.** **Check services** opens Telegram, YouTube, Instagram and ChatGPT through it, and **Test speed of working** measures every working server in a group.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

## First start

- **Windows:** the installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Keep the folder it suggests, because VPN mode needs it.
- **Android:** open the file on your phone and let Android install apps from there when it asks. [More about Android](https://github.com/Mahan-Imanian/tunray/blob/main/docs/android.md)
- **macOS:** the app isn't signed with an Apple Developer ID, so macOS stops it the first time. Open **System Settings › Privacy & Security** and choose **Open Anyway**. [More about macOS](https://github.com/Mahan-Imanian/tunray/blob/main/docs/macos.md)
- **Linux:** you need systemd, WebKitGTK 4.1 and glibc 2.35 or later, so Ubuntu 22.04 is the oldest Ubuntu that works. [More about Linux](https://github.com/Mahan-Imanian/tunray/blob/main/docs/linux.md)

## Good to know

- The Android app has been tested on virtual devices with Android 9 and 13, with no full check on a real phone yet. It has no OpenVPN.
- The Linux app has been run in virtual machines, and VPN mode hasn't been run on ARM64. The Mac app has only been run on GitHub's test machines with macOS 15.
- Decoys passed against filters built for testing. They haven't been tried on a real filtered network yet.

<details>
<summary>All known limitations</summary>

- On Windows on ARM, installing over an x64 copy, updating through winget and OpenVPN are untested.
- The Linux app was run on Ubuntu 22.04, Ubuntu 26.04 and Fedora 44. On the Mac, sleep and Wi-Fi changes are untested.
- Decoys were tested against a filter on Windows 11, Ubuntu 22.04 and a virtual Android device. On macOS 15 they connected with no filter in the way. Windows needs version 1703 or later, and a Mac needs the service that VPN mode sets up.
- Updating from inside the app works with the deb and the AppImage on Ubuntu 22.04. It hasn't been tried with the rpm or on macOS yet. If it fails, install the new file over the old one.
- On Linux and macOS, TunRay asks for your password to set up or update what VPN mode needs.
- On Windows, Linux and macOS, OpenVPN servers work in VPN mode only, with `dev tun` configs.
- On Windows, VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- TunRay disconnects for an update, and apps go online directly until it reconnects, also with the kill switch on.
- If TunRay's Windows service crashes, traffic can get out for a few seconds before the kill switch blocks again.
- When you turn on VPN mode, TunRay first turns off another VPN that takes all traffic: WireGuard tunnels on Windows, WireGuard and OpenVPN running as a service on Linux. On Windows this was tested with a stand-in service, not with the WireGuard app. Turn off any other VPN yourself, and every VPN on a Mac.
- If you start another VPN while VPN mode is on, TunRay disconnects and tells you. With the kill switch on, it keeps blocking, and you choose whether to disconnect. Next to WireGuard set up for all traffic, nothing loads until you turn one of the two off.
- When VPN mode stops right after connecting while TunRay is already trying other servers, it can go off without a message. The next version fixes this.
- On Android, the search for a working WARP route and the WARP country choice weren't tried in the final app.
- On Android, **Block traffic** ends when another VPN app takes over, because Android allows one VPN at a time.
- On Windows, while the kill switch blocks and the local network is allowed, name lookups can still go to your router, which passes them on to your provider.
- While connected, some UDP that Xray sends direct can still leave outside the tunnel (Xray issue #7533).
- Losing the internet during a test can still mark working servers as failed. Test again once you're back online, before you remove any.
- With the kill switch off, apps go online without the VPN while VPN mode is off. After sleep or a network change, TunRay keeps trying to turn it back on.
- The translations haven't been reviewed by native speakers yet.

</details>

<details>
<summary>Check a download, and what the other files are</summary>

`SHA256SUMS.txt` has the checksum of every download. To check that a file was built by this repository on GitHub, run:

```
gh attestation verify <file> -R Mahan-Imanian/tunray
```

The app uses `latest.json` and the `.app.tar.gz` file for updates. `openvpn-2.6.23.tar.gz` and `openvpn-macos-sources.tar.gz` hold the source code of the OpenVPN that comes with TunRay, as its GPLv2 licence asks.

The [privacy page](https://mahan-imanian.github.io/tunray/privacy/) lists every connection TunRay makes.

</details>
