TunRay 0.2.3 is much faster at testing, connecting and switching, and now updates itself in the background.

**Highlights**

- **Tests in a blink.** 20 servers are tested in about 0.15 s, down from 4 s. Side by side with v2rayN 7.25.6 on the same PC, v2rayN took 1.7 s.
- **Connects in under 35 ms.** The engine keeps Xray started and waiting, so connecting no longer pays for starting a process.
- **Switches with a 16–23 ms gap.** v2rayN's gap on the same PC was about 0.7 s.
- **Updates itself.** New versions download in the background and are checked against TunRay's signature. Click Update next to the TunRay name, or Restart to update in the tray, and TunRay restarts into the new version and reconnects you.
- **Dead servers cost one timeout, not two,** when another VPN is on.

How the speed was measured is in [docs/benchmark.md](https://github.com/Mahan-Imanian/tunray/blob/main/docs/benchmark.md). The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md#023---2026-12-01).

**Updating:** 0.2.1 and 0.2.2 offer this version themselves. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.3_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. |
| `TunRay_0.2.3_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |

The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install.

**Known limitations**

- VPN mode has had one full live run through the service, on Windows 11 only. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read; paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
