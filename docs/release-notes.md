TunRay 0.2.8 makes VPN mode start more reliably, tells you clearly what went wrong when it doesn't, and keeps your server list safe.

- **VPN mode waits for a slow adapter:** when Windows takes a while to set up the TunRay adapter, the connect now waits for it. Before, it could fail after 8 seconds with "Xray did not open port".
- **On means on:** VPN mode only counts as connected once the adapter has its address and Windows really sends traffic into it. If another app's routes would send traffic around the tunnel, TunRay says so instead of showing you as protected.
- **Errors you can read:** error messages stay until you close them, keep their line breaks, and put the technical details in a box you can expand, copy or open in Logs. When Xray or Wintun can't start, you see their own words.
- **Blames the right thing:** problems on your PC, like a taken port or a failed name lookup through the tunnel, say so instead of calling your server blocked.
- **Your data stays safe:** a server list, settings or subscriptions file TunRay can't read is left alone and kept as a copy, never replaced with an empty one. Every save keeps the previous version as a `.bak` file.
- **Whole PC recovers on its own:** if another app takes its local port, Whole PC picks a new one.
- **A roomier sidebar:** each item gets more space, and on a short window they all shrink to fit, so nothing scrolls. The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.8_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.8_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install, and the installer and portable zip each have a build attestation you can check with `gh attestation verify <file> -R Mahan-Imanian/tunray`.

**Known limitations**

- The VPN-mode changes in this version were checked against Xray's own behaviour and in automated tests, but haven't been run on a live VPN-mode connection yet. If VPN mode still fails to start, the error now carries the reason. Please include it when you report it.
- OpenVPN servers in VPN mode don't get the new route check yet.
- VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- If a data file is damaged and you delete it to start over, TunRay restores it from its `.bak` copy. Delete the `.bak` file too.
- OpenVPN servers work in VPN mode only, with `dev tun` configs that carry their certificates inline.
- After a rule change, IPv6 and QUIC connections keep their old route until they close.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read. Paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
