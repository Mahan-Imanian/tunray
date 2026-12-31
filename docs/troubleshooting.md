# Troubleshooting

Find what you see, then try the steps in order. If none of them help,
[open an issue](https://github.com/Mahan-Imanian/tunray/issues/new/choose) and
attach a diagnostics report (**Settings › Engine › Save report**). The report
removes server names, addresses, IDs and IP addresses, so it's safe to share.
Please don't paste share links or subscription addresses into an issue.

## Installing

**"Windows protected your PC" when running the installer.**
The installer isn't code-signed yet. Choose **More info**, then **Run anyway**.
Only download TunRay from this repository's
[Releases](https://github.com/Mahan-Imanian/tunray/releases) page, and check the
file against `SHA256SUMS.txt` (see the [user guide](user-guide.md#install)).

**The portable build won't open.**
It needs Microsoft Edge WebView2, which Windows 11 includes. On Windows 10,
install the
[WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), or
use the installer, which installs it for you.

**The desktop shortcut still shows an old icon after updating.**
Windows caches shortcut icons. The installer refreshes the cache; if the old
icon stays, sign out and back in.

## Servers and tests

**Every server fails the test.**
1. Check that the internet works without TunRay. When a connection fails,
   TunRay checks this itself and says whether your internet is down, your
   network only lets some sites through, or the server is the problem.
2. Change the test address in **Settings › Testing**. If the default one is
   blocked where you are, every server looks dead.
3. Raise **Give up after** in **Settings › Testing** for slow servers.
4. Update the subscription. Providers change server addresses and keys.
5. If servers fail only on one network, such as at work or in a country that
   filters traffic, try **Split the TLS hello** in **Settings › Censorship**.
   It helps only where a filter reads the server name, and it can slow
   connections down, so turn it off again if it changes nothing.

**"This link turns certificate checks off (insecure=1)".**
The server uses its own certificate, and its link asks to skip the check.
Xray no longer allows that. Right-click the server, pick **Trust
certificate…**, compare the fingerprint with the one your provider gives if
you can, and click **Trust certificate**. TunRay then accepts only that
certificate. If the server later gets a new certificate, it fails again:
ask your provider for the new fingerprint or a link with `pcs`. Hysteria2
servers can't be trusted this way and need a link with `pinSHA256` or `pcs`.

**"Trust certificate" says the server didn't answer.**
*"The server didn't accept the connection"* or *"didn't answer in time"*: the
server is offline or blocked on your network, so its certificate can't be
read now. Try again later or from another network. While the kill switch
blocks traffic, disconnect first.

**A Hysteria2 server with port hopping fails.**
Port hopping works only if the server accepts every port in the link's list,
usually by forwarding the range to one port. If some ports aren't open,
connections can stall after a hop to one of them. Ask your provider for the
right range, or remove the range from the link to use a single port.

**A server works in another app but fails in TunRay.**
Open **Logs** right after the test and look for the server's error.
- *"REALITY: received real certificate"*: the server's REALITY settings (public
  key, short ID or SNI) don't match what the link says, or something on the way
  intercepts the connection. Update the link from your provider.
- *"Xray rejected the config"*: Xray itself refuses the server's settings, for
  example VLESS or Trojan without TLS to a public address, which Xray 26 no
  longer allows. The message names the setting.
- *Time-outs*: the server is blocked on your network or offline.

If the other app uses a different Xray version, behaviour can differ. TunRay
pins one Xray version and checks its hash (see **Settings › Engine**).

**TunRay's delay is lower or higher than another app's.**
TunRay counts the faster of two requests over the same connection, as v2rayN
does. Apps that count only the first request also include the time to open the
tunnel, which shows roughly three to four times more for the same server.

**A speed test fails, or every server shows a low speed.**
- If every server fails, the speed test address may be blocked where you are,
  or it may not serve a file. Try another address in **Settings › Testing**,
  or **Use Cloudflare** to go back to the default.
- *"The download address returned HTTP 403"* or a similar code: the address
  refused the download. Some hosts refuse large files or many requests in a
  row.
- Speeds are capped by your own line. Check your connection's speed without
  TunRay first.
- A server that hits the time limit gets a speed from what arrived, so a short
  limit on a slow line reads low. Raise **Speed test time limit**.
- OpenVPN servers show *not supported* unless you're connected to them in VPN
  mode.

**A server is tagged "via VPN".**
It failed through your real network adapter and only answered through another
VPN that's connected. It may stop working once that VPN is off.

**An HTTP proxy server works for websites but not for calls or games.**
HTTP proxies carry TCP only. Apps that use UDP, such as calls, games and some
streaming apps, can't get through one, in VPN mode or through the local SOCKS
port. Use another server for those apps, or send them direct with a rule.

**"SOCKS and HTTP servers in VPN mode need a newer TunRay service".**
The installed VPN-mode service is from an older version and can't read these
servers. Reinstall TunRay to update it, or use App ports or Whole PC with that
server.

**An Xray config came in, but something from it is missing.**
TunRay writes what it left out to **Logs**. A TLS fragment done by a chained
`freedom` outbound isn't kept with the server: turn on **Split the TLS hello**
in **Settings › Censorship**. A fragment mask on the server's own outbound is
kept. A
chain through another server (`dialerProxy`) isn't supported, so TunRay
connects to the server directly. Outbounds that aren't servers, such as
`freedom` and `blackhole`, are left out on purpose.

**A link was skipped on import.**
The import message gives the reason for each skipped line, for example a
missing port or password, or a Hysteria2 port list that isn't made of ports
and ranges like `443,20000-30000`.

## Connecting

**"Couldn't connect" or "didn't answer".**
The message says whether the server, your network or your internet is the
likely cause. Test the server again, then try another one. With automatic
recovery on, TunRay moves to the fastest working server by itself.

**VPN mode won't start: "Windscribe blocks VPN mode" (or another VPN's name).**
That VPN's firewall or kill switch only lets traffic out through its own
adapter, so it refuses traffic from TunRay's. Turn that firewall off in the
VPN's settings, or disconnect it, then try again. App ports and Whole PC work
next to it as they are.

**VPN mode won't start: "(VPN name) is connected, and its firewall, kill switch or routes may be keeping VPN mode from starting".**
Another VPN was connected when VPN mode started, and the start failed on this
PC: the TunRay adapter didn't come up or carry traffic, Windows sent traffic
past it, or Xray stopped while setting it up. Disconnect that VPN or turn off
its firewall or kill switch, then try again. App ports and Whole PC work next
to it. The details under the message show what failed. A server that didn't
answer, or turned the sign-in down, isn't blamed on the other VPN.

**VPN mode isn't available.**
VPN mode runs through the TunRay service, which only the installer sets up. It
isn't available in the portable build. When the service can't be reached,
TunRay says why:

- *Needs TunRay installed in Program Files*: the service only runs from a
  folder Windows protects. Run the installer again and keep the folder it
  suggests.
- *The service isn't installed*: run the installer again; it sets the service
  up and says so if that fails.
- *Installed but stopped*: TunRay tries to start it by itself. If that fails,
  restart your PC; if it keeps happening, run the installer again and send a
  diagnostics report, which shows the service's state.

**A site fails with `ERR_SSL_UNRECOGNIZED_NAME_ALERT` in VPN mode.**
This happened on sites that were blocked before you connected, because Windows
reused your provider's old DNS answer. TunRay now clears the Windows DNS cache
when VPN mode starts and stops. Update TunRay, then connect again.

**VPN mode won't start: "Xray did not open port ...".**
Xray, the core TunRay runs, didn't get ready in time. Since 0.2.8 TunRay waits
while Windows is still setting up the TunRay adapter, and the message ends with
what Xray or Wintun said. If it says another app listens on the port, close
that app or try again, since TunRay picks new ports each time. Otherwise send a
diagnostics report with the full message.

**VPN mode won't start: "Xray's VPN adapter did not come up".**
Windows didn't bring up the TunRay adapter. TunRay has already tried once more
by then, after removing leftover and broken TunRay adapter devices, or without
IPv6 on the adapter if it had IPv6, and the message says what it saw last.
"Windows holds a broken TunRay adapter device" means such a device came back
or couldn't be removed: restart the PC.
"Windows didn't list it" or "Wintun was still creating it" mean the adapter
wasn't made in time. Another VPN's firewall or kill switch can cause this,
so turn it off or disconnect that VPN, or use App ports or Whole PC. "Xray
stopped while setting it up" ends with what Xray said. Otherwise restart the
PC and try again, and send a diagnostics report with the full message if it
keeps happening. If the start worked without IPv6, VPN mode skips IPv6 until
the TunRay service restarts, and IPv6 outside the tunnel is blocked meanwhile.

**VPN mode won't start: "Windows would send traffic ... past the VPN adapter".**
Another VPN or app has added routes that win over TunRay's, so traffic would go
around the tunnel. Disconnect the other VPN, then try again.

**VPN mode won't start, or a test fails: "name lookups through it failed".**
The server carries web traffic, but website names couldn't be looked up
through it, and VPN mode needs that: apps would connect and find no site. App
ports and Whole PC leave the lookup to the server, so the same server may still
work there. VPN mode asks two resolvers through the server at once, DNS over
TCP to `8.8.8.8` and DNS over HTTPS from `dns.google`, and either answering is
enough, so this means neither answered. Use App ports or Whole PC with it, or try
another server in VPN mode. While VPN mode is on, tests check these lookups
too, so a server that fails them shows as failed with this reason.

**VPN mode stops: "The server stopped answering after VPN mode went live".**
VPN mode checks that the server answers and that a name can be looked up
through it, before going live or, after a recent passed test, right after.
After going live, it checks a lookup and a request through its adapter.
Since 0.2.9 a miss is checked again with the same Xray for up to 30 seconds
while the server still answers, because the first handshakes through a server
can take a few seconds after a cold start. If it still stops, the server
stopped answering or something on this PC blocks the adapter. The message
after the colon says which. Test the server, or try App ports or Whole PC with
it.

**VPN mode fails or is slow while App ports works, on a PC with a cable and Wi-Fi.**
In VPN mode Xray sends its connections to the server out through Wi-Fi whenever
Wi-Fi is connected, even when Windows uses the cable for everything else. App
ports and Whole PC follow Windows' routes, usually the cable. If the Wi-Fi
network can't reach the server, disconnect Wi-Fi or unplug the cable so both
modes use the same network, then connect again.

**"A local port is already taken by another app".**
Another program uses port 10880 or 10881. Pick other ports in
**Settings › Local ports**. The message has an **Open Local ports** button that
takes you there.

**The sidebar says "Checking VPN mode…".**
The engine lost its link to the TunRay service while VPN mode was on. The
service keeps VPN mode running on its own, so the engine asks it again, often at
first and then every 2 seconds. VPN mode stays on if the service still runs it. It turns off with a
message when the service says it stopped, when Windows reports the service as
stopped, or after 30 seconds without an answer. If VPN mode stays on, the
service still sends its site list only to the link that started it, so
**Activity** and Xray's log lines stay empty until you connect again.

**No internet after VPN mode dropped: "Traffic blocked".**
The kill switch is on (**Settings › Connection › Block traffic if VPN mode
drops**), so nothing leaves the PC outside the tunnel until VPN mode runs
again. TunRay keeps trying to reconnect on its own for 30 minutes, and the
block stays after that. To get online straight
away without the tunnel, press **Disconnect**. If TunRay itself doesn't
respond, quit it from the tray, or restart the TunRay service in Windows
Services. The block always ends when that service stops, and 30 seconds after
no TunRay app is connected to it.

**"The kill switch can't be used while another VPN is connected".**
The kill switch blocks every adapter but TunRay's, which would cut off the
other VPN. Disconnect the other VPN, or turn the kill switch off in
**Settings › Connection**. The message has a button that takes you there.

**"Splitting the TLS hello in VPN mode needs a newer TunRay service".**
The installed service is older than the app and doesn't know the split. VPN
mode doesn't start rather than connect without it. Run the installer again to
update the service, or turn **Split the TLS hello** off in **Settings ›
Censorship**.

**"This server's TLS split, F&F or cipher suites need a newer TunRay service in VPN mode".**
The installed service is older than the app and would drop them. Run the
installer again to update the service, or turn **Stronger split for Cloudflare servers** (F&F)
off in **Settings › Censorship**. A link that carries its own splits needs the
newer service either way.

**"The kill switch couldn't be turned on" or "needs a newer TunRay service".**
Windows refused the kill switch's filters, or the installed service is older
than the app. VPN mode doesn't start without the block you asked for. Run the
installer again to update the service. If Windows keeps refusing, turn the
kill switch off and send a diagnostics report.

**"Failed tests weren't saved".**
A test ran while the kill switch blocked traffic. TunRay's own Xray can still
reach servers given by address, but name lookups and some checks can't get
out, so failures from that test say nothing about the servers. Test again
once VPN mode is connected, or after you disconnect. The same message shows when
the internet connection dropped during a test. Test again once it's back.

**"Disconnected: the engine kept stopping".**
Xray, the engine behind the connection, stopped and failed to restart several
times within a minute. A restart now only counts once Xray really listens on
its port, so a restart that can't start is no longer shown as connected.
Connect again. If it keeps happening, save a diagnostics report in
**Settings › Engine** and include it when you report the problem.

**Websites don't load after TunRay closed unexpectedly or Windows shut down (Whole PC mode).**
TunRay saves the previous Windows proxy setting before changing it and puts it
back on the next start. If Windows shut down while Whole PC was on, TunRay also
puts it back when you next sign in to Windows, even if TunRay doesn't start
then. That runs only at the next sign-in of the same Windows user, not at the
Windows sign-in screen and not for other users. Open TunRay once and it
restores the setting too. You can also turn off **Use a proxy server** in
Windows Settings › Network & internet › Proxy.

**Store apps have no internet in Whole PC mode.**
Apps from the Microsoft Store (Mail, the Store itself, some games) aren't
allowed to reach `127.0.0.1`, where Whole PC points the Windows proxy, so they
fail while it's on. Use VPN mode for them, or allow one app from an
administrator PowerShell. First find its package name:

```powershell
Get-AppxPackage *mail* | Select-Object Name, PackageFamilyName
CheckNetIsolation LoopbackExempt -a -n="<PackageFamilyName>"
```

`CheckNetIsolation LoopbackExempt -d -n="<PackageFamilyName>"` takes the
exemption back. TunRay doesn't do this for you, since it needs administrator
rights and changes a Windows setting for that app outside TunRay.

**Whole PC doesn't cover video calls, WebRTC or games.**
Whole PC sets the Windows proxy, which only carries TCP connections from apps
that follow it. UDP traffic, such as WebRTC in browsers, voice and video calls
and most games, goes out directly. Browsers can also reveal your real address
through WebRTC. Use VPN mode to send that traffic through the server too.

## OpenVPN

**"OpenVPN servers work in VPN mode only".**
App ports and Whole PC run through Xray, which can't carry OpenVPN. Switch the
mode to VPN, then connect.

**"points to a separate file. Pick that file together with the .ovpn file".**
The `.ovpn` names a certificate or key file (`ca ca.crt`) that wasn't picked
with it. Select the `.ovpn` file and its certificate and key files together in
**Open files**, or drop them on the window together. You can also open the
config in a text editor and paste each file's contents between `<ca>` and
`</ca>` (or `<cert>`, `<key>`, `<tls-auth>`, `<tls-crypt>`).

**"points to ..., which includes a folder".**
The config names the file with a folder (`keys/ca.crt` or a full path).
TunRay only reads files picked together with the `.ovpn` file, so edit the
line to the file name alone (`ca ca.crt`) and pick both.

**"isn't a certificate or key file TunRay can read" or "is larger than 64 KB".**
The picked file with that name isn't a PEM certificate or key, or is too large
to be one. Check that you picked the files that came with this config.

**"The OpenVPN server refused the username or password".**
Choose **Sign-in › Change** in the server details and enter them again. Free
or shared accounts stop working when they expire or too many people use them
at once, and other OpenVPN apps get the same refusal then. **Logs** shows the
server's reply, with its reason if it gave one.

**"The OpenVPN server turned the connection down".**
The server said no without being asked for a sign-in. Free servers do this when
they're full; try again later or pick another. If your provider gave you a
username and password, add them under **Sign-in**.

**Rules don't apply to an OpenVPN server.**
Rules reach OpenVPN servers through Xray, which runs in front of OpenVPN in VPN
mode. If another VPN blocks Xray's adapter, OpenVPN runs on its own, without
rules. Turn that VPN's firewall off or disconnect it, then connect again.

**"OpenVPN connected, but Windows doesn't send traffic into its tunnel".**
OpenVPN connected and was set to carry all traffic, but Windows routes the test
addresses (1.1.1.1 and 8.8.8.8) through another adapter. Another VPN or app
has added routes that win over OpenVPN's. Disconnect the other VPN, then try
again. TunRay checks this only when OpenVPN runs on its own. Behind Xray, the
check of Xray's adapter covers it.

**"OpenVPN signed in, but no traffic passed through its tunnel".**
The server accepted the sign-in, but nothing came back through the tunnel, not
even a TCP handshake to 1.1.1.1 or 8.8.8.8 sent from the tunnel's own address.
The server may be overloaded or may not pass traffic for this account. Try
another server. If another VPN is connected, the message names that VPN
instead, since its routes or firewall can cause this too. Disconnect it or turn
off its firewall or kill switch, then try again.

**Some options were left out.**
TunRay removed options that would run programs or write files, and listed
them. Servers almost never need them. If a server only works with one of them,
it can't be used in TunRay.

## Subscriptions

**"Couldn't download it".**
TunRay tries every route at once: directly, around another VPN that's on, and
through your live connection when **Download through the connection** is on in
**Settings › Subscriptions**. When Windows can't find the address, TunRay asks
Cloudflare's and Google's DNS too. If all fail, the provider may be down or the
address may have changed. Copy the address from your provider again.

**"None of its servers match the name filter".**
The subscription's name filter leaves out every server in the download, so
TunRay kept the servers you had. Open **Options…** in the subscription's menu
and fix or clear the filter. The dialog shows how many servers it keeps.

**A subscription comes back empty or with the wrong servers.**
Some providers send a list only to certain apps. Set a User-Agent your
provider supports, such as the one its instructions name, in **Options…**.

**"This provider limits the number of devices and needs a device id".**
Press **Send an id and try again** in the message, or turn on **Send a device
id** in the subscription's **Options…**. TunRay then sends that provider a value
that is the same at every download.

**"This subscription is already used on as many devices as the provider allows".**
Ask the provider to remove an old device, or remove it on the provider's page
if it has one. Another PC, or a new Windows account, counts as a new device.

**Update says "Nothing to download".**
Your servers came from links, a QR code or another app, so there's no
subscription address to download again. TunRay tests them instead.

## Window and tray

**The Overview shows no live speed.**
Speeds show a moment after connecting, while the Overview is on screen. They
aren't counted for OpenVPN servers. In VPN mode they need the TunRay service
from this version, so update the app if it was installed by an older
version.

**TunRay connected to another server than the fastest one.**
The fastest server didn't answer, so TunRay tested the others and connected to
the next one that works. Pick a server yourself to stay with it, or turn off
**Recover on its own** in **Settings › Automatic switching**.

**TunRay doesn't switch, although other servers work.**
The rules in **Settings › Automatic switching** leave them out. By default
that's servers that show your own country, WARP included. The line under the
rules says how many of your servers are allowed. Test your servers so TunRay
can read their countries.

**The connection moved to another server on its own.**
**Move to a much faster server** in **Settings › Testing** is on, and a
background retest found a server that answered much faster. A notice says
which one. Turn the setting off to stay on the server you pick. Recovery
after a dropped connection is a separate setting, **Recover on its own**.

**Tests start by themselves while I'm connected.**
That's **Retest in the background** in **Settings › Testing**. Set it to
**Off** to stop it, or click the test button to stop one run.

**"Another app already uses these keys" when setting a global shortcut.**
Windows lets only one app hold a key combination. Pick other keys, or close the
app that holds them and try again. If the message says another app took the
keys when TunRay started, the shortcut stays off until you set it again.

**A global shortcut does nothing.**
Open **Settings › Keyboard** and check that the shortcut is still set and has
no message under it. While you're recording new keys there, the shortcuts are
paused so pressing one records it.

## Saved data

**"Your server list wasn't saved" (or settings, subscriptions, test results).**
TunRay couldn't read that file when it started, for example after a power cut
or because another app had it locked. It leaves the file as it is instead of
saving over it, and keeps a copy named like `profiles.unreadable-<number>.json`
in the same folder. Changes you make now last only until TunRay closes. Fix or
remove the file, then restart TunRay.

**A file you deleted came back.**
Each data file keeps its previous version as a `.bak` file, and TunRay restores
a missing file from it. To start over, delete the `.bak` file too.

**"This backup was saved by a newer TunRay".**
Update TunRay on this PC, then restore the backup again.

**"profiles.json couldn't be read when TunRay started, so a backup now would miss what's in it".**
A backup now would only hold the defaults TunRay is running on. Fix or remove
the file named in the message, restart TunRay, then save the backup.

**OpenVPN servers ask for a username and password after a restore.**
Backups never hold OpenVPN passwords, since Windows protects them for one
account. Enter them again from the server's menu.

## Still stuck

Save a diagnostics report and
[open an issue](https://github.com/Mahan-Imanian/tunray/issues/new/choose) with
what you did, what you expected and what happened. Security problems go to
[private reporting](https://github.com/Mahan-Imanian/tunray/security/advisories/new)
instead.
