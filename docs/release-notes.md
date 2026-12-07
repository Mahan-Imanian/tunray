TunRay 0.2.9 is the biggest update so far. It adds a kill switch for VPN mode, a light theme, a speed test and live traffic, and it makes VPN mode and OpenVPN connect faster and more reliably.

- **A kill switch for VPN mode:** turn it on in Settings › Connection and apps can only reach the internet through VPN mode. If VPN mode drops, the window and tray say "Traffic blocked" while TunRay reconnects. Disconnect or Quit lifts the block.
- **VPN mode that connects more reliably:** IPv6 now goes into the tunnel instead of hanging outside it, a slow first handshake after going live is checked again instead of restarting, and Hysteria2 servers get a route that should let them work in VPN mode. OpenVPN servers given by name switch about 2 seconds sooner, and servers that push an option Windows can't use, like `tcp-nodelay`, now connect.
- **See how fast it really is:** a download speed test for any server or the connection in use (#16), and live download and upload speed on the Overview. Turn on Retest in the background to keep the list fresh while you're connected.
- **Light theme and a smarter window:** pick System, Light or Dark. The window opens where you left it (#18), the tray menu can connect, switch servers and change the mode, and global shortcuts work from any app.
- **More servers come in:** Xray JSON configs and subscriptions, SOCKS5 and HTTP proxies, Hysteria2 links with port hopping, and `.ovpn` files with separate certificate and key files. Share any server as a link or QR code, or change it through its link.
- **For filtered networks:** a Censorship section in Settings can split the TLS hello and set a default TLS fingerprint. Trust certificate pins a server's own certificate when its link says `insecure=1`.
- **Errors that say what to do:** a failure caused by your PC, such as a taken port, a firewall or another VPN's routes, now says what happened and what to try, in all four languages. Backup and restore in Settings keeps your servers, rules and settings safe. The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below. Windows set to light mode opens TunRay in the light theme after the update. Settings › Appearance changes it back.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.9_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.9_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode, OpenVPN and the kill switch need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install, and the installer and portable zip each have a build attestation you can check with `gh attestation verify <file> -R Mahan-Imanian/tunray`.

**Privacy:** two new connections, each only when you use the feature. A speed test downloads from Cloudflare's speed test (or an address you set) through the server being measured. While the kill switch is on, the TunRay service looks up your servers' names over HTTPS at Cloudflare and Google. A backup file holds server passwords in plain text, like share links.

**Known limitations**

- The kill switch, live speed in VPN mode, and the VPN-mode fixes for IPv6, Hysteria2 and slow starts were checked in automated tests but haven't been run on a live PC yet. While connected, some UDP that Xray sends direct can still leave outside the tunnel (Xray issue #7533).
- Splitting the TLS hello and port hopping were checked against Xray and local test servers, not against a real filter yet.
- OpenVPN servers work in VPN mode only, with `dev tun` configs. Their speed can only be tested while connected, and their live speed isn't counted.
- HTTP proxies carry TCP only, so calls and games don't work through them.
- The background retest doesn't check whether your network is metered.
- VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- After a rule change, IPv6 and QUIC connections keep their old route until they close.
- The translations haven't been reviewed by native speakers yet.
