# TunRay user guide

Everything TunRay does, in the order you'll meet it. For what happens under
the hood, see [How TunRay works](how-it-works.md). If something isn't working,
start with [Troubleshooting](troubleshooting.md).

- [Install](#install)
- [Add servers](#add-servers)
- [Test servers](#test-servers)
- [Connect](#connect)
- [Choose who uses the connection](#choose-who-uses-the-connection)
- [Kill switch](#kill-switch)
- [Censored networks](#censored-networks)
- [Subscriptions](#subscriptions)
- [Rules](#rules)
- [Activity and logs](#activity-and-logs)
- [Local ports](#local-ports)
- [Tray and notifications](#tray-and-notifications)
- [Language and theme](#language-and-theme)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Updates](#updates)
- [Your data](#your-data)
- [Uninstall](#uninstall)

## Install

Download from [Releases](https://github.com/Mahan-Imanian/tunray/releases/latest):

| File | Use it when |
|---|---|
| `TunRay_<version>_x64-setup.exe` | You want everything, including VPN mode. Installs for all users and asks for administrator rights once. |
| `TunRay_<version>_x64-portable.zip` | You can't install software. App ports and Whole PC work, but VPN mode and OpenVPN need the installer. |
| The same two names with `_arm64` or `_x86` | Your PC has an ARM processor (`_arm64`), or 32-bit Windows (`_x86`). **Settings › System › About** in Windows names yours under **System type**. The installer stops before it changes anything when the file is for another kind. |
| `TunRay_<version>_amd64.deb`, `TunRay-<version>-1.x86_64.rpm` | You use Linux on an Intel or AMD PC. Everything works, including VPN mode. For arm64, take `_arm64.deb` or `.aarch64.rpm`. See [TunRay for Linux](linux.md). |
| `TunRay_<version>_amd64.AppImage` | You use Linux and don't want to install a package. VPN mode and OpenVPN need the deb or rpm. |
| `TunRay_<version>_universal.dmg` | You use a Mac with macOS 13.3 or later. See [TunRay for macOS](macos.md). |
| `TunRay_<version>_android-universal.apk` | You use Android 7.0 or later. Smaller files for one processor type are next to it. See [TunRay for Android](android.md). |
| `SHA256SUMS.txt` | You want to check a download. |

Check a download in PowerShell and compare the result with the matching line
in `SHA256SUMS.txt`:

```powershell
Get-FileHash .\TunRay_*_x64-setup.exe -Algorithm SHA256
```

Or install it with winget, which downloads the same installer from Releases:

```powershell
winget install MahanImanian.TunRay
```

The installer isn't code-signed yet, so Windows SmartScreen may say
**"Windows protected your PC"**. Choose **More info**, then **Run anyway**.

Installing over an older version is fine: the installer closes TunRay and its
engine first (putting the Windows proxy back if it was on), then replaces the
files. Your servers and settings are kept.

## Add servers

With no servers yet, **Servers** shows one field for links and subscription
addresses. The map beside it shows your country, and the countries named in the
links you paste, before you add them.

TunRay doesn't come with servers. Bring your own, or links from a provider.
Press **Add servers** (or <kbd>Ctrl</kbd> <kbd>V</kbd> anywhere) and pick where
they are:

- **Links or subscription.** Paste share links (`vless://`, `vmess://`,
  `trojan://`, `ss://`, `hysteria2://` or `hy2://`, `wireguard://`,
  `socks://` or `socks5://`), a base64 list, a whole Clash (Mihomo) YAML,
  sing-box JSON or Xray JSON config, or an `https://` subscription address.
  The box tells you what it recognised before you add it. "Open in app" links
  from a provider's page work too, such as `hiddify://import/…`,
  `clash://install-config?url=…` or `sing-box://import-remote-profile?url=…`:
  TunRay adds the subscription inside.
- **Config file.** Drop or open one or more OpenVPN `.ovpn` or Xray `.json`
  files at once (pasting a config's text in the box above works too). Dropping them anywhere
  on the main window also works, and several screenshots of QR codes can come
  in the same way. OpenVPN options that run programs,
  read or write files or take control of OpenVPN are removed, and TunRay lists
  what it left out. If a config names separate certificate or key files
  (`ca ca.crt`, `tls-auth ta.key 1`), pick or drop them together with the
  `.ovpn` file, and TunRay puts their contents inline. It reads only the files
  you picked, matched by name, and only names without a folder (`ca.crt`, not
  `keys/ca.crt` or `..\ca.crt`). Each file can be up to 64 KB. Other picked
  files are ignored.
- **QR code.** Open, drop or paste a screenshot or photo. Every QR code in the
  image comes in. On Windows, <kbd>Win</kbd> <kbd>Shift</kbd> <kbd>S</kbd> then
  <kbd>Ctrl</kbd> <kbd>V</kbd> is the quickest way.
- **Another app.** v2rayN, NekoRay and Throne on this PC are found
  automatically. TunRay only reads them, and their subscriptions come along.
- **Your phone.** In v2rayNG, Hiddify or NekoBox, share a server as a QR code
  (or export links to the clipboard), send it to the PC, and paste it here.

An Xray JSON config can be one config, a list of configs as some providers
serve them, or a single outbound. A subscription address that serves such a
list works too. Each server in it becomes a server, named after the config's
`remarks`. Parts a server can't keep are listed in **Logs**: a TLS fragment
done by a chained `freedom` outbound (turn on **Split the TLS hello** in
**Settings › Censorship** instead) and a chain through another server, which
TunRay connects to directly. A fragment mask on the server's own outbound is
kept.

SOCKS5 proxies come as `socks://` or `socks5://` links, or from Clash,
sing-box and Xray configs. HTTP proxies come only from those configs, because
a pasted `http://` address is taken as a subscription. An HTTP proxy carries
TCP only, so in VPN mode, calls, games and other apps that use UDP may not
work through it. The server's details say so.

After an import, TunRay shows the new servers and tests them. You can turn
the automatic test off in **Settings › Testing**.

## Share and edit servers

Right-click a server to share it:

- **Copy link** puts its share link on the clipboard, in the same form other
  apps read (`vless://`, `vmess://`, `trojan://`, `ss://`, `hysteria2://`,
  `wireguard://` or `socks://`). The link carries the server's name as it is in TunRay.
- **Show QR code** shows the link as a QR code for a phone to scan, with
  **Copy image** and **Copy link**. A link too long for a QR code says so.

With several servers selected, the same menu items cover the whole selection,
and the selection bar has a button that copies all their links, one per line.
The QR code window then shows one server at a time, with arrows to move
between them. OpenVPN servers and HTTP proxies have no share link, so they're
left out, and TunRay says how many. Share an OpenVPN server's `.ovpn` file
instead. An HTTP proxy has no link because an `http://` address means a
subscription to every app.

Anyone with a link or a QR code can use the server, because it holds the
server's password or user ID. Share them only with people you trust.

**Edit link…** opens the server's link so you can change any part of it, for
example a new address, port or SNI from your provider, then **Save link**. The
server keeps its name, group and place in the list. Its old test results are
cleared, since they were measured with the old details, and TunRay tests it
again. A link that matches another server in your list is refused. Disconnect
from a server before you edit it. A server from a subscription goes back to
the provider's version at the subscription's next update.

### Groups of your own

**New group**, under your groups in the sidebar, makes a group for servers you
add by hand. Paste links, drop files or press **Add servers** while the group is
open and they go into it. In the **Add servers** window, **Add to** picks the
group. A subscription always keeps a group of its own.

Point at the signal bars on the left of a server to get a box, and click it to
select the server. The box in the list's header selects every server shown. With
servers selected, the bar below tests, moves, shares or removes them together.
**Move to group** is also in each server's menu. You can move servers into your
own groups, not into a subscription, since its next update would drop them. A server you
move out of a subscription stays where you put it when that updates.

Right-click a group of your own to rename or remove it.

## Test servers

**Test all** (or **Test group** when a group is selected) checks every server
with a real request through Xray. A server whose port answers but whose traffic
is blocked shows as failed, not as working.

You can test another group, or single servers, while a test runs. The new test
starts straight away and shares the test slots with the first. Each group shows
only its own progress, and the button beside it stops only that group's test. A
test carries on while you look at another group or page, and its progress is
there when you come back. **All** shows every running test together. A delay test also goes ahead of a running speed test, which then
carries on with the servers it has left. A speed test you start during another
test waits for it, since the two would share your line.

- The list ranks itself fastest first while the test runs. Outside a test,
  servers only move when you change the sort. Connecting or switching leaves
  them where they are.
- Click the **Server** header to sort by name, A to Z, and again for Z to A.
  Numbers count as numbers, so when a provider numbers its servers, Z to A
  puts "Server 100" above "Server 20". A third click turns the sort off. A
  sort by name stays while you test and works in every tab.
- A server is only marked failed if a second, calmer try fails too.
- Through each server that answers, a real test also downloads 64 KB and
  uploads 32 KB from Cloudflare's speed test. A server whose data stops after
  the first few packets shows as failed: filters in Iran often let a
  connection start and then stall it, so a server can answer quickly and still
  carry nothing. If Cloudflare's speed test can't be reached through a server
  at all, as with servers that refuse speed test sites, only its delay counts.
  This uses about 100 KB per working server. **Check that data flows** in
  **Settings › Testing** turns it off.
- Results are kept for each network. When this PC joins another network, the
  list shows what was last measured there, and servers not tested there yet
  show no result. TunRay keeps the results of up to 8 other networks, told
  apart by a salted hash made on this PC that never leaves it.
- Delay is the faster of two requests over one open connection, the way v2rayN
  measures it, so numbers compare across apps.
- While another VPN is connected, tests go out through your real network
  adapter, so results match your own connection. A server that only answers
  through the other VPN is tagged **via VPN**.
- OpenVPN servers can't be tested through Xray, so they get a ping instead:
  the time the server takes to answer an OpenVPN hello. It shows as **Online**
  with that ping (**Ping** in the details), and the ping stays after you
  connect. A TCP handshake alone doesn't count, since
  another VPN or a local proxy can complete one with no server behind it.
  For servers that use tls-auth, tls-crypt or tls-crypt-v2, TunRay signs or
  encrypts the hello with the key in the `.ovpn`, so they answer it too.
- <kbd>Ctrl</kbd> <kbd>T</kbd> tests the selected server, or every selected
  server after <kbd>Ctrl</kbd> <kbd>A</kbd>, Ctrl-click or Shift-click.
- **Clean up** next to the filters removes every server whose last test failed,
  except the one you're connected to. **Settings › Testing** can do this after
  each test instead, only for servers that failed in that test. It's skipped
  when nothing worked, so a dropped connection never empties your list.
- Search finds servers by name, group, protocol and transport, and by country
  when the name has a flag or a country code such as `DE`.

The test address, how many servers run at once (48 by default) and how long to
wait are in **Settings › Testing**. Lower the number if your network struggles
during a big test.

### Retest in the background

**Settings › Testing › Retest in the background** tests your servers again on
its own while you're connected, every 15, 30 or 60 minutes. It's on by
default, every 15 minutes.

- It tests the group of the server you're using, at most 200 servers with
  the live one first, 4 at a time, so it stays light next to your connection.
  The first run comes one interval after you connect.
- The progress shows next to **Test group**, and a click on it stops the run.
  Disconnecting stops it too. A test you start yourself takes its place at
  full speed.
- It never runs while another test, a speed test or a recovery is running,
  or while the kill switch blocks traffic. Servers are never removed after a
  background run, even with **Remove failed servers after a test** on.
  With it on, a test you start tries the servers that failed once more and
  removes only those that fail both times. It removes nothing if the ones
  that passed have stopped answering too.
- It doesn't check whether your network is metered, such as a mobile
  hotspot. Each run uses a little data.

**Move to a much faster server** goes with it, and is off by default. After a
background run, TunRay switches when another server in the group answered at
least twice as fast as the live one and at least 150 ms sooner. It doesn't
switch within 10 minutes of connecting or of the last switch, or while a speed
test runs or the kill switch blocks traffic. It switches the same way
recovery does: the current connection stays until the new server answers, and
a notice says where it moved. Open connections, such as a download or a call,
may drop when it switches. If the live server failed the test, normal
recovery handles it instead.

### Download speed

A delay test shows that a server answers, not how fast it is. A server can
answer in 200 ms and still be throttled to a crawl. The speed test downloads a
file through each server and shows the result in MB/s.

- Select servers (Ctrl-click, Shift-click or <kbd>Ctrl</kbd> <kbd>A</kbd>) and
  click **Speed** in the bar at the bottom, or right-click a server and pick
  **Test download speed**. The details panel has the same button. Speed tests
  never run on their own, since they use your data.
- **Test speed of working**, above the server list, measures every server of
  the group you're viewing whose last test worked, with one click. Ctrl+K has
  it too. Untested and failed servers are skipped. Each result is saved as
  soon as it's measured, so closing the app halfway keeps what was done.
- Servers are measured one at a time, because they share your line. The
  progress shows on the test button, which stops the run if you click it.
- Results go into a **Speed** column, which appears once a server has been
  measured. Click its header to sort fastest first or slowest first. The
  details panel shows the speed and when it was measured.
- To measure the connection you're using, click **Test speed** on the
  Overview's connection card, or pick **Test this connection's speed** in
  <kbd>Ctrl</kbd> <kbd>K</kbd>. It goes through the live connection in every
  mode and follows your rules, and the result is saved as that server's speed.
- OpenVPN servers run in VPN mode only, so they can be measured only while
  you're connected to one.
- The clock starts at the first byte that arrives, so setting up the tunnel
  doesn't count. A test stops once it has downloaded the size you picked or
  the time limit runs out. A slow server that hits the time limit gets a speed
  from what arrived.

**Settings › Testing** sets the size (1, 2, 5 or 10 MB, 10 by default), the
time limit (10 seconds by default) and the address. The default address is
Cloudflare's speed test, `https://speed.cloudflare.com/__down?bytes={bytes}`.
TunRay contacts it only when you run a speed test. You can use any address
that serves a file. `{bytes}` in the address is replaced with the size, and
an address without it is downloaded until the size or the time limit is
reached. **Use Cloudflare** puts the default back.

### Services

**Check services** in the details panel opens Telegram, YouTube, Instagram and
ChatGPT through the selected server and shows each one as:

- **Opens**, with the time it took.
- **Refuses this country**: the service answered with 403 or 451, which is
  how it turns away the country the server's traffic leaves from. ChatGPT
  does this for some countries.
- **Doesn't open**: no answer within the test time limit (at least 8 seconds).

It runs only when you click it, and needs no connection. OpenVPN servers
can't be checked this way, since they run in VPN mode only.

## Connect

Double-click a server, press <kbd>Enter</kbd>, or press **Connect** in the
sidebar. Without a selection, the sidebar connects to the fastest working
server.

TunRay says **Protected** once a real request has gone through the server. A
server that passed a test in the last 30 minutes goes live at once and is
checked right after; if it doesn't answer, TunRay goes back to the server you
were on and says so. Any other server is proven first: to switch, double-click
it, and TunRay moves over on the same local ports. If the new server doesn't
answer, you stay on the old one and see why.

While a connect runs, **Connect** turns into **Cancel**. You can cancel at any
point, and the connection stops at once.

When a connect fails because of something on this PC, such as a taken port, a
firewall or a stopped service, the message says what happened and what to do
next. A taken port comes with a button to **Settings › Local ports**.

When TunRay picked the server itself (**Connect** to the fastest, in the
window or with <kbd>Ctrl</kbd> <kbd>K</kbd>, or when TunRay opens) and it doesn't
answer, TunRay tests your other servers and connects to the next one that
works. A message says so. A server you pick yourself is never replaced: the
message then offers **Connect to the fastest**. This needs **Settings ›
Automatic switching › Recover on its own**, and it doesn't run while your internet is
down. It tests up to 64 servers: the ones in the same group first, then servers
of other groups that worked in their last test. OpenVPN servers are left out.

**OpenVPN servers** connect in VPN mode only; in App ports or Whole PC, TunRay
says so instead of trying. If the server asks for a username and password,
TunRay asks once and keeps the password encrypted for your Windows account;
**Sign-in** in the server details changes it. A sign-in file the config names
(`auth-user-pass pass.txt`) is read when you pick it together with the
`.ovpn` file. If the server refuses the sign-in without saying why, TunRay
tries up to 3 times, about 2 seconds apart, before it stops, since busy
servers and accounts in use on many devices often take a later try. An
OpenVPN server connects in about the time of OpenVPN's own handshake. When it
has several addresses, TunRay checks them all at once and starts with the
first that answers. While it connects, the line under the server says what is
happening, such as **Trying address 2 of 3** or **Signing in…**. One that never
answers fails after about 18 seconds. In VPN mode you can switch between an OpenVPN server
and any other server. TunRay stops one before it starts the other, and App
ports stay on until VPN mode is up. Picking several servers quickly is fine.
The last pick wins.

TunRay learns which servers keep working on each network, from tests and
connections that happen anyway. One that drops often has to be much faster to be
picked over one that keeps working. On a network it hasn't tested yet, it starts
with a server that worked on your other networks, then with one that connects the
way servers that work there do. All of this stays on your PC.

Some networks stop letting UDP through for a while. When two UDP servers at
different addresses that worked before fail within 10 minutes, and a server over
TCP works, TunRay takes that as the reason, tries TCP servers first for up to an
hour, and says so above the server list. What it
learned about the UDP servers is kept. It ends sooner when a UDP server works
again or you change networks.

When the server stops answering, TunRay tests every server of its group at
once, also those that failed their last test, keeping the current connection
until one answers. It moves to the fastest that answers, about 2 seconds after
the server was found dead in tests. While none answers,
it tries them all again every 2 seconds. A server from another group takes over
only after 10 seconds without an answer from the group, and then the fastest of
the others wins. TunRay then keeps
checking the group and goes back once it answers twice in a row. A server
from the same provider with the same account wins when it is within 100 ms of
the fastest, since sites are more likely to see the same exit. It notices within about 2 seconds when apps keep sending and
nothing comes back, and also from the check every 30 seconds. While nothing
answers it keeps trying every 10 seconds, then every 30, with servers that
haven't had a turn yet in a big group. After sleep or a network change it starts the connection afresh.
If VPN mode can't start again then and the kill switch is off, VPN mode goes off
and apps go online without it. TunRay says so and keeps trying to turn it back
on: after 3 seconds, then waiting longer each time, up to a minute. It tests the
server first and starts VPN mode only once one answers. **Stop trying**, picking
a server or changing the mode ends that. To keep apps off the internet
meanwhile, turn on the [kill switch](#kill-switch).
After 30 minutes without a connection TunRay stops trying and says so. That
includes VPN mode that is on while no server answers: it goes off then. With the
kill switch on, the internet stays blocked. With it off, apps go online without
the VPN, so sites see your real address. Time
asleep or without any network doesn't count, and a network change, waking the
PC or a connection that held for 5 minutes starts the 30 minutes again. Press
**Connect** to go on.
If TunRay's engine crashes while VPN mode is on, the app starts it again and it
reconnects by itself, with the kill switch on or off. After a fourth crash
within 10 minutes it stays off and tells you, and with the kill switch on the
internet stays blocked. Restarting the computer isn't a crash: **When the app
opens** in Settings decides what happens then.
Turn the moving off with **Settings › Automatic switching › Recover on its own**.

### Choosing where TunRay may switch

**Settings › Automatic switching** sets which servers TunRay may use when it
changes the server by itself: recovery, going back to your group, moving to a
faster server, retries while the kill switch blocks traffic, and **Fastest**. It
also covers **Connect** in the tray and its shortcut when the server you used
last can't be used. A server you pick yourself always connects.

- **Never switch to my own country** is on by default. It skips servers that
  show sites the country you're in, WARP included. If you connected to a
  server in your own country yourself, or have no others, those servers stay
  allowed.
- **Your country** is read over your own internet while no VPN is on. Until
  that works, TunRay goes by the time zone of Windows when it belongs to one
  country, such as Iran. You can also pick it yourself. When it isn't known,
  Settings says that the rule isn't working.
- **Countries to switch to**: any, the same as the server you connected to, or
  only the ones you list.
- **Countries to never switch to** are skipped whatever the other rules allow.
- **Groups to switch to**: any, the same group, or only the ones you list.

A name such as "DE 1" doesn't prove where a server is, so TunRay reads the
country through the server before it moves there. When a rule depends on the
country and it can't be read, that server isn't used. While the kill switch
blocks traffic nothing can be tested first, so TunRay goes by the country it
read before, or else the name. If a server TunRay picked turns out to be in the
wrong country, it looks for another.

When no allowed server answers, TunRay stays on the one you have, keeps
checking, and tells you how many working servers the rules left out. To make
sure no app uses your own connection meanwhile, use the
[kill switch](#kill-switch).

Switching to another Xray server, by hand or on its own, changes the running
connection in place. In App ports and Whole PC the local ports stay open; in
VPN mode the adapter stays up, so apps don't see a network change. A
different server still means a different exit, so open connections through
the old one are reset and apps reconnect at once. Hysteria2, WireGuard and
OpenVPN servers start afresh instead.

### Live traffic

While you're connected, the sidebar shows the download and upload speed above
the mode switch, with a chart of the last 40 seconds and what was received
and sent since you connected. A short window keeps the speeds and a smaller
chart. The Overview's Health card shows a **Traffic** part:
the download and upload speed right now, the data downloaded and uploaded
since you connected, and a chart of the last minute's speeds (download in the
accent colour, upload in orange). The numbers count everything your apps send
through TunRay, including sites your rules send directly. They count from
zero again after you disconnect, and carry on across a switch to another
server.

The speeds are read only while the window is on screen, or while the tray
tooltip shows them, so they cost nothing otherwise. They aren't counted for
OpenVPN servers, and in VPN mode they need the TunRay service from this
version.

## Choose who uses the connection

Click the mode in the sidebar and pick one:

| Mode | What goes through the server | Notes |
|---|---|---|
| **VPN** | Every app, through a virtual network adapter. | A new install picks it each time TunRay opens. Needs the installer (it runs through the TunRay service). Next to another VPN it goes through that VPN, unless its firewall blocks other adapters. DNS is answered through the server, and DNS outside the tunnel is blocked. The optional [kill switch](#kill-switch) also blocks other traffic while VPN mode is down. |
| **Whole PC** | Apps that follow the Windows proxy setting: browsers and most apps. | The previous proxy setting comes back on disconnect, after a crash on the next start, and after Windows shut down with it on at your next sign-in. It carries TCP only, so WebRTC, calls and most games go out directly, and Store apps need an exemption (see [Troubleshooting](troubleshooting.md)). |
| **Apps** | Only apps you point at the local SOCKS5 or HTTP port. | See [Local ports](#local-ports). |

A new install of TunRay picks VPN mode each time it opens. If you updated from
an older version, it keeps the mode you used last. Change either in **Settings ›
Connection › Open in VPN mode**. Without the TunRay service,
as in the portable version, it always keeps the last mode.

If another VPN is connected, TunRay shows its name in the sidebar. App ports
and Whole PC still work. VPN mode works too unless that VPN's firewall or kill
switch only lets traffic out through its own adapter, as Windscribe's does;
TunRay then names it, and you can turn that firewall off or disconnect it.

On Windows and Linux, connecting in VPN mode first turns off another VPN that
takes all your traffic, and TunRay tells you which one. This works for WireGuard
tunnels, and on Linux also for OpenVPN running as a system service, if your account may administer the
computer. TunRay doesn't turn that VPN back on. VPNs from other apps stay on, and
so do VPNs that only lead to some networks, and one your server was only
reachable through.

If you start another VPN that takes all your traffic while VPN mode is on,
TunRay disconnects after a few seconds and tells you which VPN took over. With
the kill switch on, TunRay stays connected and keeps blocking, because
disconnecting would lift the block. A message then offers a **Disconnect**
button. If you turn the kill switch off while that VPN is still on, TunRay
disconnects then. WireGuard set up for all traffic blocks everything outside its
own tunnel, TunRay too, so nothing loads until you turn one of the two off.

## Kill switch

**Settings › Connection › Block traffic if VPN mode drops** keeps your apps
off the internet whenever VPN mode isn't carrying their traffic. It's off by
default and works in VPN mode only.

With it on:

- Traffic outside TunRay's adapter is blocked from the moment you connect
  until you press **Disconnect**. That covers a connect that's still running,
  a switch to another server, and VPN mode dropping.
- If VPN mode drops, or a switch to another server fails, the sidebar and
  Overview say **Traffic blocked**, and the tray says "Blocked until VPN mode
  reconnects". TunRay starts the last working server again after 3 seconds,
  then keeps trying, waiting longer each time, up to a minute. With **Recover
  on its own** on, each round also tries the server's group and the best
  server of your other groups. After 30 minutes without a connection it stops
  trying, and traffic stays blocked until you connect, disconnect or turn the
  kill switch off. If the very first connect fails, TunRay doesn't retry on its own: traffic stays
  blocked until you connect again or disconnect.
- **Disconnect** ends the block, and traffic goes out directly. Quitting
  TunRay or leaving VPN mode ends it too. While traffic is blocked, the mode
  can't be changed until you disconnect.
- **Let the local network through** (on by default) keeps printers, shared
  folders and other devices on your network reachable while traffic is
  blocked.
- **Test a server outside VPN mode** (off by default) lets apps reach one server
  you pick directly on your own internet, for 10 minutes. Everything else stays
  blocked. It turns off by itself, when you disconnect and when TunRay
  restarts. It can't be used for the server you're connected through. Any app
  on this PC can reach that server while it's on, so your real IP address is
  visible to it.
- Tests that fail while traffic is blocked aren't saved, since the test's own
  traffic couldn't get out. TunRay says how many results it left out.
- Turning the kill switch on or off while VPN mode is connected applies at
  once, without reconnecting.

TunRay's own Xray and OpenVPN, the TunRay service, DHCP and IPv6 neighbour
discovery still get through, so the PC keeps its network address and VPN mode
can reconnect. Windows can't look names up while traffic is blocked, so the
service looks up your server's name itself, over HTTPS from Cloudflare
(1.1.1.1) or Google (8.8.8.8). When neither answers, it uses an address it
found in the last day.

The block can't outlive TunRay. Windows removes it as soon as the TunRay
service stops, and the service ends it 30 seconds after no TunRay app is
connected to it, for example after a crash or when you sign out of Windows.

The kill switch can't be used while another VPN stays connected, because it
would cut that VPN off. TunRay says so when you connect. If the TunRay service
is older than the app, VPN mode doesn't start with the kill switch on, and
reinstalling TunRay updates the service.

## Censored networks

**Settings › Censorship** holds ways to reach your servers on networks that
filter them. Leave them off unless servers fail only on such a network.

- **Split the TLS hello** (off by default) sends the start of each connection
  in small pieces, so a filter that reads the server name has a harder time.
  It's used for TLS and REALITY servers over TCP, WebSocket, gRPC,
  HTTPUpgrade and XHTTP, in every mode. It can slow connections down a
  little. **How to split** sets which packets are split (`tlshello` for only
  the TLS hello, or a range like `1-3` for the first packets of any kind), the
  piece size in bytes and the pause between pieces in milliseconds. Sizes and
  pauses are ranges, and each piece picks a value in between. **Use the usual
  values** puts back `tlshello`, `100-200` and `10-20`.
- **Stronger split for Cloudflare servers** (F&F, off by default) splits the TLS hello twice
  in a row, the first time into pieces of 0, 104 and 1 bytes and then the
  next write into 114 and 1 byte pieces 1 ms apart, and builds the hello with
  Go's own TLS (`unsafe`) and a fixed list of 13 cipher suites. These are the
  values PattN and Free-Configs publish for Cloudflare-fronted servers on
  Irancell-type networks. It's used for TLS servers over TCP whose link brings
  no splits of its own, in place of **Split the TLS hello**. REALITY servers
  don't use it. Its first piece is an empty TLS record, which Cloudflare
  accepts but a server running Xray's TLS itself may refuse, so leave it off
  for such servers.
- **Default TLS fingerprint** is the browser your TLS servers see TunRay as,
  for links that don't name one. Links that name one keep it. **Xray
  default**, the default, keeps what TunRay did before. **No disguise**, Go's own TLS
  (`unsafe`), is the easiest to spot and lets a link's cipher suites apply. Hysteria2 servers don't use
  it.

- **Find a split that works on its own** (on by default): when a TLS or
  REALITY server fails a test, its second try runs as it is, with **Split the
  TLS hello** and, for TLS servers, with F&F and a decoy, all at once. The
  first of those that works, in that order, is kept for that server on this
  network and used whenever it connects there, and the server shows a
  **split**, **F&F** or **decoy** tag.
  A later test that finds it working as it is clears it. A server that
  doesn't answer when you connect is tried the same way before TunRay gives up
  on it, so it needs no test first. The line under its name then says
  **Trying ways past a filter…**. Servers whose link
  brings its own splits, and servers behind an entry server, are left as they
  are.

A **decoy** helps where the network blocks a server by its name. TunRay first
sends a TLS hello for `chatgpt.com`, which networks in Iran let through on
Cloudflare's addresses as of December 2026. It is made to end before the
server, so only the network sees it, and the real connection follows. It works
for TLS servers over TCP on Windows 10 (1703), Windows 11, Linux and macOS. It needs no
driver or administrator rights, except on a Mac, where it needs TunRay's service, which VPN
mode sets up the first time you turn it on. After that, decoys work in every
mode. VPN mode needs the
TunRay service from the same version. On Windows, servers aren't tried with a
decoy while VPN mode runs with the kill switch on, because the kill switch
blocks those tests.

Links from PattN, PattNG and Free-Configs keep the splits (`fm`), cipher
suites (`cs`), curves (`cp`) and `unsafe` fingerprint they carry, and so do
Xray configs with a `finalmask` fragment or `cipherSuites`. A link's own
splits win over F&F and over **Split the TLS hello**. A REALITY link that asks
for `unsafe` gets Chrome, since Xray refuses Go's own TLS for REALITY.

Changing any of these while connected dials the server again inside the running connection, without reconnecting. In VPN mode the
split needs the TunRay service from the same version. If the service is
older, VPN mode doesn't start with the split on for a server it applies to,
and reinstalling TunRay updates the service.

**Hysteria2 port hopping.** A Hysteria2 link can list several ports, like
`hysteria2://…@example.com:443,20000-30000` or `mport=20000-30000`. TunRay
then changes port every 30 seconds, or as often as the link's `hop-interval`
says (from 5 seconds up). The server list tags such servers **port hopping**.
The server has to accept every port in the list, usually by forwarding the
range to one port. It works together with salamander and gecko obfuscation.

**Servers with their own certificate.** Some links say `insecure=1` because
the server uses a certificate no browser would trust. Xray no longer accepts
that setting, so these servers fail, and the failure now says why. To use one
anyway, right-click it and pick **Trust certificate…**. TunRay connects to
that server, shows the SHA-256 fingerprint of the certificate it shows and
asks before trusting it. Trust it only if you expect this server to use its
own certificate. If someone on the network was in the way just then, the
certificate is theirs, so compare it with the fingerprint your provider gives
if you can. Once trusted, TunRay accepts that certificate and no other, and
tests the server again. When the server gets a new certificate, disconnect from it and pick **Trust a
new certificate…** in its menu. A pin the provider's link brings can't be
replaced this way. Updating the subscription keeps the trusted
certificate as long as the provider's link still says `insecure=1`. This works for servers over TCP. A Hysteria2 link
with `insecure=1` needs a new link with `pinSHA256` or `pcs` from your provider.

**Cloudflare WARP.** Open **Add servers › WARP** and press **Set up WARP**.
TunRay asks Cloudflare for a set of WARP keys for this PC, tries many ways to
reach WARP on your internet (WireGuard, HTTP/2 and HTTP/3, each with different
addresses, ports or site names), connects again with the best ones to see that
they hold, and sends some data through them. It usually takes 10 to 20 seconds,
longer where little gets through, and uses up to about 10 MB. A picture shows
each try leaving this PC and stopping at your network or reaching Cloudflare.
You can close the panel while it looks, and the result waits there.

If your network blocks the request for keys, TunRay sends it through one of your
servers that passed a test in the last day, so Cloudflare sees that server's
address. With no such server, set WARP up once on another network, such as a phone
hotspot. TunRay keeps the keys once it has found a WARP server that works. A
search that finds none asks for new keys next time.

What works is saved in the group **WARP**: the best one, and a spare of the
other kind when both WireGuard and HTTP/2 or HTTP/3 got through. Press
**Connect** to use the best one. It looks past the VPN while one is connected,
so the result is right for your own internet. Looking again updates the servers
it added and keeps their keys.

WARP gives you an IP address of Cloudflare, so sites don't see your own. On its
own it doesn't hide your country: IP checkers still show it, and sites that turn
your country away still do. Cloudflare has no setting for another country.

**WARP country**, in **Settings › Connection** and in a WARP server's details,
lists the countries you have a server in. Pick one and TunRay reaches WARP
through your best server there, so WARP should show that country. The delay you
see is then the whole way, through both. It works only while one of your servers there
does. With none left, WARP doesn't connect, so sites never see your own country
by surprise. WireGuard and HTTP/3 can't go through an HTTP proxy. **Same as
mine** goes back to WARP on its own.

**New IP**, in the sidebar, on **Overview** and in the live server's menu, gets
another address from WARP when a site has blocked or limited yours. It
reconnects, so open downloads and calls stop for a moment, and skips the last
few addresses you had. Cloudflare keeps a small set for each country (15
different ones were seen on one line in Iran) and shares them between WARP
users, so an address can come back later. WARP over WireGuard already changes
the address by itself from one connection to the next. WARP over HTTP/2 keeps
one until you change it.

TunRay keeps WARP working by itself. It remembers what got through on each
network you use and sets your WARP servers to it when you join that network
again. When WARP stops working, or every server fails, it looks for a new way
in the background and tells you when it finds one. On a network it hasn't
seen, it looks once while you're disconnected, and while you stay disconnected it
checks the saved route every 6 hours.
On metered connections it only looks after WARP fails. **Settings › Keep WARP
working on every network** turns this off. **WARP settings…** shows when the
current network was last checked and what works there. You can still press
**Find what works** in the message, or **Find what works here…** in the
server's menu, to look right away. What a setup you run or a change you make
by hand finds becomes the network's first choice, so TunRay never puts back an
older one over it.

**Set it up by hand** adds one the way you want it. Pick:

- **HTTP/2**, over TCP, **HTTP/3**, over QUIC (UDP), or **WireGuard**, over
  UDP. Which one gets through depends on your network and changes over time,
  so try another if one fails.
- **Start like a call (STUN)**, for HTTP/3 and on by default: TunRay first
  sends a packet like the start of a call. Some networks cut UDP connections
  they don't recognise after a few packets.
- **Send random packets first**, for WireGuard and on by default: it helps on
  networks that recognise how a WireGuard connection starts.
- **WARP address**: IPv4, IPv6 if your internet provider gives you one, or
  **Other** for an IP address of WARP you know works. IPv6 can work where
  WARP's IPv4 address is blocked. Without IPv6 on your connection, the test
  says so.
- **Port**, for WireGuard and HTTP/3: one of the ports WARP answers on.
  HTTP/3 also works on 8095, 1701, 4500, 4443, 8443 and 500, which some
  mobile networks let through when 443 is cut. HTTP/2 always uses 443.
- **Site name the network sees (SNI)**, for HTTP/2 and HTTP/3. A site that's
  allowed where you are, such as `chatgpt.com`, often gets through. Leave it
  empty for Cloudflare's own.
- **Show an allowed site first (decoy)**, for HTTP/2 on Windows 10 (1703),
  Windows 11, Linux and macOS: it helps on networks that block connections by site
  name. The automatic setup tries it by itself, except on Windows while VPN mode
  runs with the kill switch on.
  [Censored networks](#censored-networks) says how a decoy works.

If Cloudflare's registration is filtered on your network, connect to any
working server first and try again: TunRay then asks through that connection.
**WARP settings…** in the server's menu changes these and keeps the
keys. WireGuard and MASQUE need different keys, so to change between them, add
another WARP server. A MASQUE one has no share link. A WireGuard one does, but
use its keys on one device at a time. Use a WARP server on its own, or as a
subscription's **Entry server** so the subscription's servers are reached
through WARP (see
[Subscriptions](#subscriptions)).

### Entry server

A server you added yourself can go through another server when it doesn't work on
your network. Pick **Entry server** in its menu, then a WARP server or any other
that isn't OpenVPN and has no entry server of its own. There are two ways to use it:

- **Only when needed:** TunRay tries the server directly first,
  with its other ways past filters. If only the entry gets through, TunRay uses it
  on that network. A test or another network tries a direct connection again.
- **Always:** TunRay never connects to the server directly, also not in tests. If
  you remove the entry server, the server doesn't connect until you pick another
  one or none.

The choice stays on this device and isn't part of a shared link. For servers from a
subscription, set it in the subscription's **Options…**.

### Clean Cloudflare address

Many servers sit behind Cloudflare and are reached by their domain: TLS over
WebSocket, gRPC, XHTTP or HTTPUpgrade. Networks slow or block some of
Cloudflare's addresses and not others, so such a server can work again at
another address of the same network. Right-click it and pick **Find a clean
Cloudflare address…**. TunRay tests the server at 96 random addresses from
Cloudflare's published ranges, one per /24, keeping its domain as SNI and
Host, and lists the 5 fastest that worked. **Use** moves the server to that
address and tests it again. The menu item shows only for servers this can
work for: not for a server behind an entry server, on a port Cloudflare
doesn't serve (it serves 443, 2053, 2083, 2087, 2096 and 8443), at an address
outside Cloudflare's ranges, or while you're connected to it. A server whose
address is a domain may still be behind another CDN; then none of the
addresses work. A subscription's server keeps the new address when the subscription
updates, as long as the provider still lists it.

## Subscriptions

A subscription is a provider address TunRay downloads again to keep the list
current. Add one by pasting its `https://` address in **Add servers**.

- **Update** in the toolbar (or <kbd>Ctrl</kbd> <kbd>U</kbd>) downloads all of
  them. When you have no subscriptions, Update tests your servers instead.
- Automatic updates run every 6, 12 or 24 hours, or a custom number of hours,
  in **Settings › Subscriptions**. A provider's own interval wins for its
  subscription.
- Every route is tried at once: the normal route, your real adapter when
  another VPN is on, and your live connection when **Download through the
  connection** is on. The first answer wins.
- Servers keep their test results across updates. Servers the provider dropped
  are removed, except the one you're connected to.
- When the provider sends them, the subscription shows its title, traffic
  used, expiry date and support links, and warns 3 days before expiry and at
  90% of the traffic. Pick its group to see the traffic and expiry above the
  server list.
- **Options…** in a subscription's menu sets four things for it, and saving
  updates it once:
  - **User-Agent**: what TunRay tells the provider it is. Some providers send
    a different list to each app, for example only to `clash`. Leave it empty
    to send TunRay's own.
  - **Send a device id**: for providers that limit how many devices use a
    subscription. The id is a random-looking value that stays the same for
    this provider and differs for every other one. It's off until you turn it
    on, and when a provider asks for it, the message offers to send it.
  - **Only keep servers whose name matches**: a regular expression on server
    names, case ignored, such as `Germany|NL`. Start it with `!` to drop the
    servers that match instead, such as `!expire|traffic` for the info lines
    some providers add. The dialog shows how many of the servers in your list
    it keeps. Servers it leaves out are removed at each update. If it leaves
    none, the update fails and your servers stay as they were.
  - **Entry server**: a server from outside this subscription that its
    servers are reached through. Some apps call it the previous proxy. Use it
    when a provider turns away addresses from your country, or when its
    servers are blocked where you are but the entry server gets through. A
    WARP server (see [Censored networks](#censored-networks)) is a common
    pick. Tests, speed tests and connects all go through it. If you remove the
    entry server, the subscription goes back to connecting directly. A server
    whose own subscription has an entry server can't be one.

## Rules

**Rules** decides which sites go through the server, go direct, or are blocked.

- **Presets:** Iranian sites (`.ir`, `.ایران` and Iranian sites on other
  domains such as Digikala, Aparat and Snapp), Chinese sites (`.cn` and large
  services such as WeChat, Taobao and Bilibili), Russian sites (`.ru`, `.su`,
  `.рф` and large services such as VK, Yandex and Ozon) and a short ad and
  tracker block list. The lists are built in and change only with the app.
- **Your own rules:** type a site or address. `example.com` covers the site
  and its subdomains. You can also write `full:example.com` (that name only),
  `keyword:example` (any name containing it), or an IP address or range such
  as `10.0.0.0/8`. Names in other scripts, such as `пример.рф`, work as typed.
- **App rules:** **Pick an app** lists the apps running now, with each app's
  own icon and name. Search it by name, file or folder, and pick one with the
  mouse or the keyboard. You can also browse for any `.exe`. You can also type a name such as `Telegram.exe`. Everything that
  app sends follows the rule. Names are matched exactly as written, so keep
  the capital letters Windows shows.
- **Order:** the first rule that matches decides. Drag one of your rules by the
  dots on its left to move it, or focus the dots and press the up or down arrow
  key.
- **Changing a rule:** click **Direct**, **Through proxy** or **Blocked** in its
  row and pick another. You don't need to delete it and add it again.
- **Check a site** tells you which rule a site would match.
- Rules apply to OpenVPN servers too. If another VPN blocks the adapter Xray
  uses, the OpenVPN server still connects, but without rules.
- Rule changes reach the running connection in well under 100 ms, in every
  mode, without disconnecting you. Pages that are already open move to the
  new route at once. IPv6 and QUIC connections keep their old route until
  they close. In the portable build, open connections keep their old route
  until they reconnect.

## Activity and logs

**Activity** lists every site your apps reached this session and how it was
routed. The menu on a site's row turns it into a rule. **Logs** shows the engine's
messages; you can copy them or save a diagnostics report from
**Settings › Engine**, which removes server names, addresses, IDs and IP
addresses so it's safe to share.

## Local ports

| Setting | Default | What it does |
|---|---|---|
| SOCKS5 port | `10880` | For apps with a SOCKS proxy setting, such as Telegram. |
| HTTP port | `10881` | For browsers, terminals and apps with an HTTP proxy setting. |
| Ask for a password | On | Apps need the username and password from the copied address, so nothing on this PC uses the connection without you knowing. |
| Share with other devices | Off | Listens on your network, so a phone or another PC can use this PC's address and port. |

The ports stay the same when you switch servers, so apps pointed at them keep
working. **Overview** shows the addresses to copy.

## Tray and notifications

- The tray icon is in colour while you're protected and grey when you aren't.
  Hover it to see the server, or "Blocked" while the kill switch blocks
  traffic. Turn on **Settings › General › Show speed in the tray tooltip**
  to also see the download and upload speed while you're connected. It's off
  by default.
- Right-click it for the menu. It's in the language you picked in TunRay.
  - **Connect** connects to the server you used last, or the fastest one from
    the last test. While you're connected it says **Disconnect**.
  - **Connect to** lists up to 5 servers you used lately, then the 3 fastest
    from the last test. Servers that failed their test, need a username and
    password, or are OpenVPN servers outside VPN mode aren't listed.
  - **Mode** switches between **App ports**, **Whole PC** and **VPN mode**.
    **VPN mode** opens the window and turns it on there, so you see any
    question from Windows and the result. While the kill switch blocks traffic
    only **VPN mode** can be picked.
  - **Open TunRay** and **Quit**.
- If a connect started from the tray fails while the window is out of sight, a
  notification says so. Open TunRay to see why.
- The window opens where you left it and at the same size. A maximized window opens maximized. If that
  place is gone, for example because a monitor was unplugged, the window opens
  centred on the screen instead. When the monitor's scale changed, the size
  follows it.
- If VPN mode drops while the kill switch is on and the window is out of
  sight, a notification says traffic is blocked.
- When TunRay connects, switches or disconnects while its window is out of
  sight, a Windows notification tells you.
- Closing the window quits TunRay and disconnects. Nothing of TunRay keeps
  running after that: its engine, the VPN-mode service and every Xray or
  OpenVPN core stop with it. The service starts only when you use VPN mode.
- **Settings › General** can start TunRay with Windows (quietly, in the
  tray) and connect when it opens, to the last or the fastest server.

## Finding your way in Settings

Settings is one page that scrolls from **General** to **About**. The list on the
left follows along, and a click on a section glides there. The **i**
next to a setting explains it in full. <kbd>Ctrl</kbd> <kbd>K</kbd> finds a
setting by name and opens it, along with servers, countries and commands.

## Language and theme

**Settings › General** switches between English, فارسی, 中文 and Русский.

Animations are on whatever Windows is set to. **Reduce motion** in
**Settings › General** turns them off.

The same page picks the theme. **System**, the default, follows the
light or dark setting in Windows and changes when Windows does. **Light** and
**Dark** stay as you set them. <kbd>Ctrl</kbd> <kbd>K</kbd> has the same three
choices.

## Keyboard shortcuts

### Global shortcuts

**Settings › Keyboard › Global shortcuts** sets keys that work anywhere in
Windows, while another app is in front or TunRay is in the tray. Both are off
until you set them.

- **Connect or disconnect** does the same as **Connect** in the tray menu. It
  connects to the server you used last, or the fastest one from the last test,
  and disconnects while you're connected or the kill switch blocks traffic.
  It doesn't change the mode. If no server can be picked, the window opens.
- **Show TunRay** brings the window to the front.

Click the field, then press the keys. A shortcut needs <kbd>Ctrl</kbd>,
<kbd>Alt</kbd> or <kbd>Win</kbd> together with another key, for example
<kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>V</kbd>. <kbd>Esc</kbd> cancels.
The cross beside a shortcut turns it off. If another app already uses those keys,
TunRay says so and keeps the old ones. If another app takes them before
TunRay starts, the shortcut stays off and Settings says why. Setting it again,
with other keys or the same ones once that app is closed, turns it back on. Some keys that Windows keeps for itself, such as
<kbd>Win</kbd> <kbd>L</kbd>, never reach TunRay.

### In the window

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd> <kbd>K</kbd> | Search or run any command |
| <kbd>Ctrl</kbd> <kbd>1</kbd> … <kbd>6</kbd> | Switch pages |
| <kbd>Ctrl</kbd> <kbd>F</kbd> | Search the list |
| <kbd>Ctrl</kbd> <kbd>V</kbd> | Add servers from the clipboard (links or a QR code image) |
| <kbd>Ctrl</kbd> <kbd>U</kbd> | Update subscriptions |
| <kbd>Ctrl</kbd> <kbd>T</kbd> | Test the selected servers |
| <kbd>Ctrl</kbd> <kbd>A</kbd> | Select every server shown |
| <kbd>↑</kbd> <kbd>↓</kbd> <kbd>PgUp</kbd> <kbd>PgDn</kbd> <kbd>Home</kbd> <kbd>End</kbd> | Move through servers |
| <kbd>Shift</kbd> with those keys | Select a range of servers |
| <kbd>Space</kbd> | Add the server to the selection, or take it out |
| <kbd>Shift</kbd> <kbd>F10</kbd> or the menu key | Open the server's menu |
| <kbd>Enter</kbd> | Connect to the selected server |
| <kbd>F2</kbd> | Rename the selected server |
| <kbd>Del</kbd> | Remove the selected server (press twice) |
| <kbd>Ctrl</kbd> <kbd>Enter</kbd> | Add what you pasted |
| <kbd>Esc</kbd> | Clear a search or selection, or close a dialog |

## Updates

TunRay keeps itself up to date. It checks GitHub a few seconds after it starts,
when you open its window after more than an hour, and every 6 hours. When a new
version is out it downloads it in the background and checks that it is signed
with TunRay's key. Nothing interrupts you: an **Update** button appears next to
the TunRay name at the top of the sidebar, and **Restart to update** appears in
the tray menu.

Click either one when it suits you. TunRay closes, installs the update, opens
again and reconnects to the server you were on. In tests in a Windows virtual machine that took
from one to several minutes. From the moment TunRay closes until it reconnects,
the VPN and the kill switch are off and apps go online directly. On Linux and
macOS the update installs first, so that starts only at the restart.
Windows asks for permission because TunRay installs for all users, and Linux
asks for your password for the deb and rpm packages. If you say no, nothing
changes and the update stays ready.

After the restart, a window shows the main changes in that version, each with
its own picture. **Open its settings** takes you to the change's setting, and
**Every change** opens the full list on GitHub. To see the window again, click
**What's new** in **Settings › About**.

If GitHub is blocked on your network and you are connected, the check and the
download go through your server. **Settings › About** shows where the update
stands, with **Check now**, what's new, and **Update automatically**, which
turns the background checks off. The portable zip can't update itself; it
shows the new version and links to the download.

## Your data

| Where | What |
|---|---|
| `%LOCALAPPDATA%\app.tunray.desktop\` | Servers, subscriptions, settings, test results, the local-port password and a small rotating log. Each data file keeps its previous version next to it as a `.bak` file. `window.json` holds the window's place and size, the tray menu's text, the servers you used lately and the global shortcuts. |
| `Downloads\tunray-backup-*.json` | Backups, only when you save one. |
| `%ProgramData%\TunRay\` | The service's copy of Xray and its VPN-mode config. Only SYSTEM and Administrators can write here. |

TunRay has no accounts or telemetry. It connects to your servers, downloads
your subscriptions, and fetches the test address. After each connect it asks
Cloudflare's `1.1.1.1`, through the server, which IP address and country sites
see, and shows them in the server's panel. While a
[switching rule](#choosing-where-tunray-may-switch) needs countries, tests ask the
same through each server that answers, and TunRay asks once over your own
internet, while no VPN is on, to learn your country. That is repeated when
the network changes and every 6 hours. When a connection fails it
also makes one direct request to the test address and opens a TCP connection to
Cloudflare, Google and Quad9 (`1.1.1.1`, `8.8.8.8`, `9.9.9.9` and their IPv6
addresses, port 443), to tell whether your internet, your network or the server
is the problem. In VPN mode, name lookups go through your server to Google: as
plain DNS over TCP to `8.8.8.8` and over HTTPS to `dns.google`, both at once.
With an OpenVPN server they go through its tunnel to `8.8.8.8` over TCP and to
`1.1.1.1` (Cloudflare) over HTTPS, or to the VPN DNS setting (1.1.1.1 unless
changed) when OpenVPN runs on its own. The plain lookups can be read by the
server and the networks after it. While the [kill switch](#kill-switch) is on, the
TunRay service looks up server names over HTTPS from Cloudflare and Google
outside the tunnel, so those two see the names of the servers you connect to.
**Check services** opens `web.telegram.org`, `www.youtube.com`,
`www.instagram.com` and `api.openai.com` through that server, only when you
click it. **Find a clean Cloudflare address** connects to the server through
about 100 Cloudflare addresses, with your server's own domain.
Real tests download 64 KB from and upload 32 KB to Cloudflare's speed test
(`speed.cloudflare.com`) through each server that answers, unless **Check
that data flows** is off. When you run a [speed test](#download-speed), it downloads from Cloudflare's
speed test (`speed.cloudflare.com`) or the address you set, through the
servers being tested. When Windows can't find a subscription's address, TunRay
looks that name up at Cloudflare (`1.1.1.1`) and Google (`8.8.8.8`). When you set up [WARP](#censored-networks), it gets keys
from Cloudflare and sends it up to about 10 MB of test data, outside any VPN.
**New IP** asks Cloudflare (`1.1.1.1`) for your WARP address, through WARP.
It also checks GitHub for new versions, as described in [Updates](#updates).

[Live traffic](#live-traffic) is counted on this PC. Xray serves its byte
counters on a port at 127.0.0.1, which only this computer can reach, and
TunRay reads them from there. Any program on this PC, under any account, could
read those counters too, also in VPN mode, where that Xray runs as the TunRay
service.

### Backup and restore

**Settings › Backup** moves your setup to another PC, or brings it back after
a reset or a reinstall.

- **Save a backup** writes your servers, subscriptions with their options,
  rules and settings to `tunray-backup-<date>-<time>.json` in your Downloads
  folder. The time in the name is UTC.
- The file holds your servers' passwords, UUIDs and keys in plain text, like
  share links do. Keep it somewhere private and don't attach it to an issue.
  TunRay only writes it when you ask and never sends it anywhere.
- It leaves out OpenVPN usernames and passwords, which are protected for your
  Windows account and can't be read elsewhere. Those servers ask for them
  again after a restore. It also leaves out the local-port password, test
  results and the connection mode.
- To restore, drop the file on the Backup section or click **Choose a file…**. TunRay
  shows when it was saved and how many servers, subscriptions and rules it
  holds, next to what you have now. Nothing changes until you confirm.
- **Add to my list** brings in only what you don't have yet. **Replace my
  list** swaps your servers, subscriptions and rules for the file's and
  disconnects you. **Also restore settings** takes the file's settings too,
  such as ports, tests and censorship. The connection mode stays as it is.
- A backup from a newer TunRay is refused, and so is any file that isn't a
  TunRay backup. Nothing changes then.
- Before a Replace, your current list is saved as a backup in your Downloads
  folder, and the message after the restore names the file. Restore that file
  with Replace to undo it.

## Uninstall

Use **Settings › Apps** in Windows, or run `uninstall.exe` in the install
folder. The uninstaller closes TunRay, removes the VPN-mode service, and puts
the Windows proxy back if TunRay had changed it. Your servers in
`%LOCALAPPDATA%\app.tunray.desktop\` stay unless you delete that folder.
