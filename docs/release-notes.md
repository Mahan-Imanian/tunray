TunRay 0.3.1 runs on Android, Linux and macOS as well as Windows. Tests now send real data through each server, so one that only looks alive shows up as failed, and TunRay finds a working server faster when yours stops. It can also reach servers that your network blocks by name.

- **Android (beta):** one app for phones and tablets with Android 7.0 or later. A map shows your servers by country, with the delay of the fastest one in each. It has WARP, delay and speed tests, decoys and rules for each app. It finds new versions by itself.
- **Linux and Mac (beta):** the same window and engine, with VPN mode, Whole PC, App ports, the kill switch, WARP and OpenVPN. Linux comes as a deb, an rpm and an AppImage for x86_64 and arm64. The Mac app is one file for Apple silicon and Intel.
- **A new way past name blocks:** when a TLS server fails a test, TunRay also tries it with a decoy. The network first sees a site it allows, then your real connection goes through. Servers that work this way show a **decoy** tag, and setting up WARP tries it too. It needs no driver or administrator rights, except on a Mac, where it needs the service that VPN mode sets up. The method comes from patterniha and parsa222 (Decoy222 in PattN).
- **Tests that catch throttled servers:** each server that answers downloads 64 KB and uploads 32 KB, so one whose data stops after the first few packets fails the test. Results are kept for each network you use.
- **Shorter waits for tests:** servers that don't answer no longer hold up the ones that do. You can also test several groups at the same time.
- **Easier to find things:** Settings is one page you can scroll, and **Ctrl+K** finds any setting by name. Click **Server** above the list to sort by name, with the highest numbers first on the second click.
- **A working server sooner:** when yours stops answering, TunRay tests its whole group at once and moves to the fastest that answers. It leaves the group only after 10 seconds without an answer from any of it.
- **You decide where it may move:** **Settings › Automatic switching** takes countries to allow or avoid and which groups to use. TunRay doesn't switch by itself to a server that shows sites your own country, unless you let it.
- **WARP looks after itself:** TunRay remembers what got through on each network, and looks for another way in the background when WARP stops working.
- **Find out what a server is good for:** **Check services** opens Telegram, YouTube, Instagram and ChatGPT through it. **Test speed of working** measures every working server in a group with one click. For a server behind Cloudflare, **Find a clean Cloudflare address…** tries 96 addresses and moves it to the one you pick.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** on Windows, 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below.

**VPN mode when you open it:** a new install picks VPN mode each time it opens. After an update, TunRay keeps the mode you used last. **Settings › Connection › Open in VPN mode** changes either.

**Which file do I need?**

| System | File |
|---|---|
| Windows 10 and 11, 64-bit | `TunRay_0.3.1_x64-setup.exe`. Keep the folder it suggests (Program Files) so VPN mode works. |
| Windows, without installing | `TunRay_0.3.1_x64-portable.zip`. App ports and Whole PC only. It can't update itself. |
| Android 7.0 or later | `TunRay_0.3.1_android-universal.apk`. One file for every phone and tablet. |
| Debian and Ubuntu | `TunRay_0.3.1_amd64.deb`, or `TunRay_0.3.1_arm64.deb` for arm64 |
| Fedora and openSUSE | `TunRay-0.3.1-1.x86_64.rpm`, or `TunRay-0.3.1-1.aarch64.rpm` for arm64 |
| Linux, without installing | `TunRay_0.3.1_amd64.AppImage`, or `TunRay_0.3.1_aarch64.AppImage` for arm64. App ports and Whole PC only. |
| macOS 13.3 or later | `TunRay_0.3.1_universal.dmg` |

`SHA256SUMS.txt` has the checksums. `latest.json` and the `.app.tar.gz` file are used by updates. `openvpn-2.6.23.tar.gz` and `openvpn-macos-sources.tar.gz` hold the source code of the OpenVPN that comes with TunRay, as its GPLv2 licence asks.

**Windows:** the installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**.

**Android:** open the file on your phone and let Android install apps from there when it asks. [More about Android](https://github.com/Mahan-Imanian/tunray/blob/main/docs/android.md)

**Linux:** you need systemd, WebKitGTK 4.1 and glibc 2.35 or later, so Ubuntu 22.04 is the oldest Ubuntu that works. [More about Linux](https://github.com/Mahan-Imanian/tunray/blob/main/docs/linux.md)

**macOS:** the app isn't signed with an Apple Developer ID, so macOS stops it the first time. Open **System Settings › Privacy & Security** and choose **Open Anyway**. [More about macOS](https://github.com/Mahan-Imanian/tunray/blob/main/docs/macos.md)

You can check that a file was built here with `gh attestation verify <file> -R Mahan-Imanian/tunray`. The [privacy page](https://mahan-imanian.github.io/tunray/privacy/) lists every connection TunRay makes.

**Known limitations**

- The Android app has been tested on virtual devices with Android 9 and 13, with no full check on a real phone yet. It has no OpenVPN.
- The Linux app has been run in virtual machines with Ubuntu 22.04, Ubuntu 26.04 and Fedora 44. VPN mode hasn't been run on arm64.
- The Mac app has only been run on GitHub's test machines with macOS 15. Nobody has used it day to day yet, and sleep and Wi-Fi changes are untested.
- Decoys passed against a filter built for testing, on Windows 11 and Ubuntu 22.04. On macOS 15 they connected from GitHub's test machines, with no filter in the way. On Android they passed a test filter in a virtual device. They haven't been tried on a real filtered network yet. Windows needs version 1703 or later.
- Updating from inside the app works with the deb and the AppImage on Ubuntu 22.04. It hasn't been tried with the rpm or on macOS yet. If it fails, install the new file over the old one.
- On Linux and macOS, TunRay asks for your password to set up or update what VPN mode needs.
- On Windows, Linux and macOS, OpenVPN servers work in VPN mode only, with `dev tun` configs.
- On Windows, VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- On Windows, while the kill switch blocks and the local network is allowed, name lookups can still go to your router, which passes them on to your provider.
- While connected, some UDP that Xray sends direct can still leave outside the tunnel (Xray issue #7533).
- The translations haven't been reviewed by native speakers yet.
