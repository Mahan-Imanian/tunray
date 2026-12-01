TunRay 0.2.0 makes testing and switching faster and more honest, adds Hysteria2 and QR code import, and tells you when it connects while the window is out of sight.

**Highlights**

- **Tests that match your own connection.** Delay is measured the way v2rayN measures it, and the list ranks itself fastest first while a test runs. With another VPN connected, tests go through your real network adapter; a server that only answers through that VPN is tagged "via VPN".
- **Hysteria2 works,** including salamander obfuscation. Links that pin the server certificate (pcs, vcn) or use Encrypted Client Hello (ech) pass those settings to Xray.
- **A rebuilt Add servers window.** Paste links or a subscription, open a QR code screenshot or photo, bring servers and subscriptions over from v2rayN, NekoRay or Throne, or send them from your phone. New servers are tested straight away.
- **Know you're connected without looking.** A Windows notification says when TunRay connects, switches or disconnects while its window is hidden, and the tray icon turns from grey to colour.
- **Clearer failures.** When a connection fails, TunRay checks the network and says whether your internet is down, your network only lets some sites through, or the server is blocked or offline.
- **Subscriptions** show the provider's traffic, expiry and support link, warn before they run out, download over every route at once, and can update every few hours on a schedule you pick.
- **Remove failed servers** in one click, or after every test.
- **Quieter and quicker.** Far fewer toasts, faster connecting and switching, the window closes at once, and the window uses far less CPU while connected.
- New installs start in VPN mode. The installer closes TunRay before updating, so files are no longer locked.

The full list is in the [changelog](https://github.com/Mahan-Imanian/tunray/blob/main/CHANGELOG.md#020---2026-12-01).

**Which file do I need?**

| File | What it is |
|---|---|
| `TunRay_0.2.0_x64-setup.exe` | The installer. Most people want this one. It also installs the service VPN mode needs. |
| `TunRay_0.2.0_x64-portable.zip` | Runs from any folder without installing. App ports and Whole PC work; VPN mode needs the installer. |
| `SHA256SUMS.txt` | Checksums for both. |

The installer isn't code-signed yet, so Windows may say "Windows protected your PC". Choose **More info**, then **Run anyway**.

**Known limitations**

- VPN mode has had one full live run through the service, on Windows 11 only. It's unavailable if TunRay is installed outside Program Files.
- Hysteria2 links with port hopping (a port range) are skipped on import.
- Newer NekoBox builds keep their profiles in a database TunRay can't read; paste their share links instead.
- The translations haven't been reviewed by native speakers yet.
