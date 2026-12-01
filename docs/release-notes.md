TunRay 0.2.2 fixes the Ctrl 1 to Ctrl 6 shortcuts that 0.2.1 broke, and the rest of the issues from the 0.2.0 review.

**Highlights**

- **Ctrl 1 to Ctrl 6 switch pages again,** on any keyboard layout.
- **Clearer state.** If the window loses its link to the engine, the sidebar says it is reconnecting instead of still showing "Protected".
- **Connect uses the highlighted server,** even when a filter or group hides your earlier pick.
- **Safer on shared PCs.** Other accounts on the same PC can no longer read TunRay's engine connection or VPN-mode activity log.
- **Whole PC mode keeps the Windows proxy on** when switching servers, even if the old ports take a moment to free up.
- **Server addresses in non-Latin scripts** now work.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md#022---2026-12-01).

**Updating:** 0.2.1 offers this version itself. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.2_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what in-app updates use. |
| `TunRay_0.2.2_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by in-app updates. You don't need to download it. |

The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. In-app updates are checked against TunRay's own update key before they install.

**Known limitations**

- VPN mode has had one full live run through the service, on Windows 11 only. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read; paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
