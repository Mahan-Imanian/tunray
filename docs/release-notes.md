TunRay 0.2.1 adds updates from inside the app and fixes the bugs a full review of 0.2.0 turned up.

**Highlights**

- **Updates from inside the app.** TunRay checks GitHub for a new version every 6 hours and asks before installing it. The download must carry TunRay's signature, and the app opens again on the new version. Later, Skip this version, Check now and a switch to turn checks off are in the dialog and in Settings › About.
- **Hysteria2 in VPN mode.** Hysteria2 servers now work in VPN mode too, not only with App ports and Whole PC.
- **No more engine crash** on a line that is only a protocol name, such as "ss" or "vmess", pasted or in a subscription.
- **VPN mode stays on** when you change other settings, and Disconnect always wins over a connect that is still starting.
- **Shortcuts on Persian and Russian keyboards.** Ctrl K, Ctrl T and the rest now work whatever the keyboard layout.
- **Safer removing.** Removing the server you are connected to asks first, and bulk remove and subscription updates keep it.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md#021---2026-12-01).

**Updating from 0.2.0:** 0.2.0 can't update itself, so install this version once with the installer below. From 0.2.1 on, TunRay offers each new version itself.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.1_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what in-app updates use. |
| `TunRay_0.2.1_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by in-app updates. You don't need to download it. |

The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. In-app updates are checked against TunRay's own update key before they install.

**Known limitations**

- VPN mode has had one full live run through the service, on Windows 11 only. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read; paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
