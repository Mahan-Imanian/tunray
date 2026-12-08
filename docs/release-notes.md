TunRay 0.2.10 makes VPN mode steadier. Switching servers no longer hangs on the VPN adapter, sites load through servers whose lookups used to time out, and Chrome works through servers without IPv6. It also adds F&F for Cloudflare servers on filtered networks.

- **Switch servers without the 15-second hang:** in VPN mode, a switch right after a failed or cancelled start could wait 15 s and fail with "Xray's VPN adapter did not come up", even on a healthy server. TunRay now waits for Windows to remove the old adapter, clears broken ones, and tries once more if the adapter still fails.
- **Sites load in VPN mode through more servers:** some servers that test fine gave no working connection in VPN mode because every name lookup timed out. Lookups now go through the server to Google over TCP and HTTPS at once, and the first answer wins. TunRay also checks lookups before going live, so a server that can't carry them says so instead of connecting to nothing.
- **Chrome works through servers without IPv6:** Chrome showed ERR_CONNECTION_CLOSED for every site through some servers while other browsers worked. The adapter now gets IPv6 only for servers that have reached an IPv6 site.
- **F&F for Cloudflare servers:** a new switch in Settings › Censorship sends the TLS hello the way PattN and Free-Configs do for Cloudflare-fronted servers on Irancell-type networks. Links that bring their own splits, cipher suites or curves keep them.
- **Clearer reasons when it fails:** an OpenVPN server that signs in but passes no traffic now says so, an adapter that doesn't come up says what Windows showed, and a failure next to another VPN names that VPN, in all four languages.
- **Runs on a fresh Windows:** TunRay no longer needs the Visual C++ Redistributable. If the engine restarts while VPN mode is on, it picks the session back up instead of showing Not protected. The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md).

**Updating:** 0.2.1 and later offer this version themselves. You can also run `winget upgrade MahanImanian.TunRay` once winget has it. 0.2.0 can't update itself, so install it once with the installer below.

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.10_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs, and it is what updates use. Keep the folder it suggests (Program Files) so VPN mode works. |
| `TunRay_0.2.10_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work, but VPN mode, OpenVPN and the kill switch need the installer. It can't update itself and links to the download instead. |
| `SHA256SUMS.txt` | Checksums for both. |
| `latest.json` | Used by updates. You don't need to download it. |
| `openvpn-2.6.23.tar.gz` | The source code of the OpenVPN that comes with TunRay, published as its GPLv2 licence asks. You don't need it to use TunRay. |

Windows 10 and 11, 64-bit. The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**. Updates are checked against TunRay's own update key before they install, and the installer and portable zip each have a build attestation you can check with `gh attestation verify <file> -R Mahan-Imanian/tunray`.

**Privacy:** in VPN mode with an Xray server, lookups now go through the server to Google only, as plain DNS over TCP to 8.8.8.8 and over HTTPS to `dns.google`. The plain DNS can be read by the server and the networks after it. Cloudflare is no longer asked for Xray servers.

**Known limitations**

- The switching fix passed a stress test in a Windows 11 VM, where the old build didn't show the fault either, so it isn't confirmed yet on a PC where it happens.
- F&F passed Xray's config check and a partial live test against a local server. Its first split starts with an empty TLS record, which some servers refuse. It hasn't been run on a filtered network.
- The IPv6 fallback, the OpenVPN no-traffic message and naming the other VPN were checked in automated tests but haven't been run live yet.
- While connected, some UDP that Xray sends direct can still leave outside the tunnel (Xray issue #7533).
- OpenVPN servers work in VPN mode only, with `dev tun` configs.
- VPN mode is unavailable if TunRay is installed outside Program Files, or next to a VPN whose firewall blocks other adapters.
- The translations haven't been reviewed by native speakers yet.
