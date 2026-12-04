TunRay 0.2.7 makes connecting, switching and stopping faster, and rules now apply while you're connected.

- **Cancel any connect:** while TunRay connects, the Connect button turns into Cancel and stops it at once. Disconnect is instant too.
- **Rules apply live:** a rule change applies to the running connection in well under a second, without a reconnect. Pages already open move to the new route.
- **App rules:** send a whole app direct or through the server, or block it. Pick it from the apps running now, with their icons and names, or browse for its `.exe`.
- **Faster OpenVPN:** in VPN mode an OpenVPN server connects in about the time of its own handshake. A server that never answers fails after about 8 seconds instead of 30.
- **A steady list:** servers keep their place when you connect or switch, and only move after a test.
- **Fairer tests:** a server is only marked failed when a second try fails too.
- **Fixes:** websites behind OpenVPN in VPN mode, older `.ovpn` files (Blowfish, `udp-client`), real pings for tls-auth and tls-crypt servers, and more. The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.7_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.7_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install, and each file has a build attestation you can check with `gh attestation verify <file> -R Mahan-Imanian/tunray`.

**Known limitations**

- VPN mode has been run live on one Windows 10 PC and one Windows 11 PC so far. It's unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters (Windscribe's, for one).
- OpenVPN servers work in VPN mode only, with `dev tun` configs that carry their certificates inline.
- After a rule change, IPv6 and QUIC connections keep their old route until they close.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read. Paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
