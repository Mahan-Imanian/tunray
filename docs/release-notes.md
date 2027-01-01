TunRay now runs on **Windows, Android, Linux and Mac**. This version has a new way to reach servers your network blocks, and it finds you another server when yours stops working.

<p align="center"><img src="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/release-hero.webp" alt="TunRay 0.3.2 for Windows, Android, Linux and Mac. The desktop app and the Android app with sample data." width="900"></p>

**Fixed in 0.3.2:** when VPN mode stops right after connecting, TunRay now always tells you. If TunRay on your Android phone says "failed its integrity check", you have an early test build, and this version replaces it.

## Download

| Your device | Get this one | Other versions |
|---|---|---|
| **Windows** 10 and 11 | [**Installer**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_x64-setup.exe) | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_arm64-setup.exe) · [32-bit](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_x86-setup.exe) (Windows 10) |
| **Android** 7.0 or later | [**APK**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_android-universal.apk) | Smaller: [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_android-arm64.apk) · [ARMv7](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_android-armv7.apk) · [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_android-x86_64.apk) · [x86](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_android-x86.apk) |
| **Mac**, macOS 13.3 or later | [**DMG**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_universal.dmg) | One file for Apple silicon and Intel |
| **Ubuntu and Debian** | [**deb**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_amd64.deb) | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_arm64.deb) |
| **Fedora and openSUSE** | [**rpm**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay-0.3.2-1.x86_64.rpm) | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay-0.3.2-1.aarch64.rpm) |
| **Other Linux** | [**AppImage**](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_amd64.AppImage), without VPN mode | [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_aarch64.AppImage) |

The middle column is right for most people. Already have TunRay 0.2.1 or later on Windows? It offers this update itself.

Portable for Windows, without VPN mode: [x64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_x64-portable.zip) · [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_arm64-portable.zip) · [32-bit](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.2/TunRay_0.3.2_x86-portable.zip)

Install help: [English](https://github.com/Mahan-Imanian/tunray#installation) · [فارسی](https://github.com/Mahan-Imanian/tunray/blob/main/README.fa.md) · [Русский](https://github.com/Mahan-Imanian/tunray/blob/main/README.ru.md) · [简体中文](https://github.com/Mahan-Imanian/tunray/blob/main/README.zh-CN.md)

## TunRay on your phone

The Android app puts your servers on a map and shows the delay of the fastest one in each country. Tap once to connect. Speed tests, WARP and rules for each app are there too.

<p align="center"><img src="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/release-android.webp" alt="Two Android screens with sample data: a server list sorted by delay, and a map with the connection to Frankfurt." width="900"></p>

## Reach servers your network blocks

Some networks block a server by its name. When a test fails, TunRay tries again with a decoy: the filter first sees a site it allows, and your real connection follows. Servers that connect this way get a **decoy** tag.

<p align="center"><img src="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/release-decoy.webp" alt="How a decoy works. First a decoy names a site the filter allows and never reaches the server. Then your connection passes the filter and reaches your server." width="900"></p>

The method comes from patterniha and parsa222 (Decoy222 in PattN).

## A new look on your computer

Windows, Linux and Mac share the same redesigned app. Settings is on one page, your own servers can go into groups, and you can select several at once.

<p align="center"><img src="https://raw.githubusercontent.com/Mahan-Imanian/tunray/main/docs/assets/release-desktop.webp" alt="The redesigned desktop app with sample data: the server list in dark and the overview in light." width="900"></p>

## Also new

- **Finds another server for you.** When yours stops answering, TunRay tests its whole group and moves to the fastest one that works. You choose which countries and groups it may use.
- **Comes back by itself.** After a drop or a crash, TunRay keeps trying to reconnect for up to 30 minutes. With the kill switch on, traffic stays blocked meanwhile.
- **Spots servers that stall.** Every test also moves a little data, so a server that answers and then stops is marked as failed.
- **Another way to a single server.** Send it through WARP or one of your other servers with **Entry server** in its menu.
- **Handles blocked UDP.** When a network stops letting UDP through, TunRay tries your TCP servers first.
- **Shows what a server is good for.** Check Telegram, YouTube, Instagram and ChatGPT through it, or test the download speed of every working server in a group.
- **Faster tests.** Servers that don't answer no longer hold up the rest.

See the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md) for everything.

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
