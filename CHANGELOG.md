# Changelog

All notable changes to TunRay are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Until 1.0, minor
versions may change behaviour and settings.

## [Unreleased]

## [0.3.2] - 2027-01-01

### Fixed

- When VPN mode stopped right after connecting while TunRay was already trying other servers, it could go off without a message. TunRay now says so.
- Android: two test builds from before the release were also numbered 0.3.1 and can't start Xray, so WARP and every server fail with "failed its integrity check". The higher number lets them update. The published 0.3.1 files were never affected.

## [0.3.1] - 2027-01-01

0.3.0 was tagged but never published, so this version brings its changes too.

### Added

- TunRay for Android 7.0 and later, as one APK for every phone and a smaller one for each processor type. It runs the same engine and Xray 26.12.31 over Android's own VPN, and has subscriptions, links, QR codes, delay and speed tests, group-first recovery, WARP, decoys for servers blocked by name, an entry server for each subscription, local SOCKS5 and HTTP ports, per-app rules, presets for Iranian, Chinese and Russian sites, a Quick Settings tile, updates from GitHub, and English, Persian, Russian and Chinese. It has no OpenVPN. It has been tested on virtual devices, with no full check on a real phone yet. [docs/android.md](docs/android.md) covers it.
- TunRay for 32-bit (x86) and ARM64 Windows 10 and 11, each with its own installer and portable zip and with Xray, Wintun and OpenVPN for that processor. An installer for another kind of Windows stops before it changes anything and names the file to download.
- Servers blocked by name can connect with a decoy, on Windows 10 (1703), Windows 11, Linux and macOS. The network first sees a TLS hello for a site it allows, sent so that it ends before the server, and then lets the real connection through. A TLS server that fails a test is tried this way too, next to the split and F&F, and shows a **decoy** tag where it works. Behind Cloudflare, TunRay also tries the server at an address where the allowed site is known to open. It needs no driver or administrator rights, except on macOS, where the service that VPN mode sets up sends it. In VPN mode it needs the service from this version. The method comes from patterniha and parsa222 (Decoy222 in PattN).
- WARP uses the decoy too, on the same systems. The WARP search also tries HTTP/2 with a decoy, and a server set up that way keeps it. TunRay asks for WARP keys with a decoy when a direct request gets no answer, next to the split. **Show an allowed site first (decoy)** in a WARP server's settings turns it on by hand. When the network blocks the request altogether, TunRay asks through one of your own servers that passed a test in the last day.
- **Ctrl+K** finds settings by name and opens Settings at the one you pick, next to servers and commands.
- The server list sorts by name with a click on the **Server** header, A to Z or Z to A. Numbers count as numbers, so Z to A puts "Server 100" above "Server 20". The order stays while you test and works in every tab.
- You can make your own groups for servers you add by hand, separate from your subscriptions. **New group** is in the sidebar, **Add servers** asks which group they go into, and servers can be moved between your groups.
- A box appears on the left of a server when you point at it. Select several to test, move, share or remove them together.
- **WARP country** in **Settings › Connection** picks the country WARP comes out in. Cloudflare gives WARP the country your connection comes from, so for another one TunRay reaches WARP through your best server there. Without a server in that country, WARP doesn't connect.
- TunRay learns which servers keep working on each network, from tests and connections that happen anyway, and picks and tries those first. On a network it hasn't tested, it starts with what worked elsewhere. This stays on your device.
- When a network stops letting UDP through, TunRay notices that several UDP servers failed while TCP still works, tries TCP servers first for up to an hour, and says so above the server list. What it learned about the UDP servers is kept for when UDP works again.
- **Settings › About** has a **Buy me a coffee** button for anyone who wants to support TunRay. It opens the page in your browser, and TunRay itself loads nothing from there.
- **Entry server** in the menu of a server you added yourself sends its connections through another server, such as WARP. Use it only when the server does not connect directly, or always. With **Always**, TunRay never connects to that server directly, also not in tests.
- Turning on VPN mode turns off another VPN that takes all traffic first. On Windows that works for WireGuard tunnels, on Linux for WireGuard connections and OpenVPN running as a system service. With the kill switch on, the block is up before the other VPN goes down. TunRay tells you which one it turned off, and leaves VPNs for single networks alone.
- When you start another VPN that takes all traffic while VPN mode is on, TunRay disconnects instead of fighting it, and says which VPN took over. With the kill switch on, TunRay stays connected and keeps blocking, and a message with a Disconnect button tells you that the other VPN wants to connect. If you turn the kill switch off while that VPN is still on, TunRay disconnects then.

### Changed

- Xray is now 26.12.31.
- **Restart to update** now says that TunRay disconnects for the update, and that apps go online directly until it reconnects.
- A new install picks VPN mode each time it opens. An update keeps the mode you used last. **Settings › Connection › Open in VPN mode** changes either. Without the TunRay service, as in the portable version, the last mode stays.
- Testing a list with many dead servers takes far less time. TunRay first checks which servers' ports open, tests those straight away and gives the silent ones a second try meanwhile. In a test with 61 servers, 60 of them dead, the working one showed after 2.6 seconds instead of 9.9, and the whole run took 10.9 seconds instead of 47.5. **Servers at once** is 48 by default, up from 16, and a setting still at 16 moves to 48.
- You can test several groups at the same time. A test you start while another runs begins straight away and shares the test slots with it. In a test with a group of 150 servers that never answered, 5 servers from a second group all had their result within 1 second. A delay test started during a speed test runs first, and the speed test then carries on with the servers it has left. Your own test also takes over from a background retest at full speed. Each group shows only its own progress and stops only its own test.
- Settings has a new layout. Every section is on one page that scrolls from **General** to **About**, and the list beside it follows along. A click on a section glides there, and the mark in the list moves with the page. **Connection** shows which apps each mode covers, the local ports show the whole address, and longer explanations are behind an **i**. Language, theme and startup are under **General**, the diagnostics report is under **Engine**, and **Backup** has its own section.
- Switches, choices, sliders, fields and buttons have a new look, the same everywhere in the app. The options of a choice sit in one capsule, and a raised part slides to the one you pick.
- With no servers yet, **Servers** has one field for links and subscription addresses. A map beside it shows your country, and the countries named in the links you paste, before you add them. WARP, import from another app, and files, QR codes or your phone are below the field.
- The sidebar shows the mode in use and which apps it covers. A click opens all three modes, each with the apps it covers.
- Menus, windows, the search window and the bar over selected servers are now glass: they blur what lies behind them. Lists and settings stay solid, so text on them reads as before.
- **Rules** has one large field for a new rule, with the app picker in it, and one control below it for where the site or app will go.
- Rules of your own have a handle on the left. Drag it, or use the arrow keys on it, to change the order. A click on **Direct**, **Through proxy** or **Blocked** in a rule changes it there.
- After **Restart to update**, a window shows the biggest changes with a picture of each and opens their settings. **What's new** in **Settings › About** opens it again.
- **Settings › Backup** shows what a backup will hold. Restoring first shows what is in the file next to what you have, and asks whether to add or replace only then. **What TunRay sends** is in **Settings › About**.
- **Your country** shows the flag, the name and whether TunRay found it or you picked it. Global shortcuts show their keys, or **Set keys**.
- **Test address** is one field you can type in, with the other addresses in a menu beside it.
- **Settings › Keyboard** holds the shortcuts you can set. The user guide lists all the others.
- The search window (**Ctrl+K**) stays in place while you type, shows each server's delay and country when known, and matches words instead of loose letters.

### Fixed

- When another VPN cuts TunRay off while VPN mode and the kill switch are on, the window keeps showing the connection with its Disconnect button, and TunRay checks the connection again once that VPN is off. Before, it said **Not protected** while the block stayed on, and didn't come back by itself.
- With VPN mode and the kill switch on, TunRay no longer says that the kill switch blocked a test when the servers it left out only needed a decoy, and background retests no longer show that message.
- When VPN mode ends by itself, TunRay connects again. Before, it stayed off, and with the kill switch on, the block ended too.
- While TunRay is open, another program on the PC can no longer stop its VPN mode. The service only takes that from the TunRay that started it.
- Automatic WARP setup now searches near what already answered and tries fewer ports that don't.
- A server your network blocks by its name can connect at the first try. When it doesn't answer, TunRay tries it with the split, with F&F and with a decoy before it gives up, and keeps what works. Before, that only happened in a test. If no other server answers either, the likeliest ones are tried the same way. **Settings › Censorship › Find a split that works on its own** turns it off.
- When a network answers in a server's place or resets the connection, the message says the network probably blocks the server by its name. Before, it said the server was blocked or offline.
- When a filter gives a server's name a made-up private address, TunRay looks the name up over HTTPS and uses the real one. Servers on your own network keep working.
- When the cable is pulled or the network adapter goes off during a test, servers that work keep their last result instead of showing as failed, and TunRay says how many results it left out. With a router that is on but has no internet, they can still show as failed.
- **Remove failed servers after a test** tests the servers that failed once more, and removes only those that fail both times. If the servers that passed have stopped answering too, it removes nothing. One short internet outage no longer costs you working servers, but a server can still be removed if the internet drops during both tries.
- After a crash of the TunRay service, the app looks at once instead of after 2 seconds, so VPN mode and the kill switch's block come back sooner. Traffic can still get out in between.
- VPN mode comes back by itself after TunRay's engine crashes, also with the kill switch off. Before, it stayed off until you connected by hand if the session had ended too. After a fourth crash within 10 minutes it stays off and tells you.
- TunRay stops trying to reconnect after 30 minutes without a connection and tells you. With the kill switch on, traffic stays blocked. With it off, VPN mode goes off and apps go online directly. Before, it tried without an end.
- In App ports and Whole PC, TunRay connects again by itself when Xray keeps stopping. Before, it stayed disconnected.
- A server TunRay picks that doesn't answer gives way to another one also when a filter blocks TunRay's own internet check.
- Disconnecting while TunRay looks for a server that answers ends the search. Before, TunRay could connect again, or say that your server isn't answering after you had disconnected.
- VPN mode comes back by itself when it can't start again after sleep or a network change, for example when the cable is back before the internet is. Before, it stayed off until you connected again, unless the kill switch was on. While it's off, apps go online without the VPN. TunRay now says so, and **Stop trying** ends the tries.
- Overview, Rules, Activity, Logs and Settings open without an empty moment the first time.
- The search window, menus and the country list open faster. They no longer blur or redraw the rest of the app, and long lists draw their rows as you scroll.
- Two tests or connections starting at the same moment can no longer pick the same local port.
- A server that already has its result can be tested again, or edited, while the rest of a test goes on.
- **Automatic** in **Settings › Automatic switching › Your country** shows the flag and name of the country TunRay found.
- In Persian, the search box in the sidebar and the shortcuts in the search window line up right to left.

## [0.3.0] - 2026-12-29

### Added

- **Settings › Connection › Test a server outside VPN mode** lets apps reach one server directly for 10 minutes while the kill switch blocks everything else. It's off by default, turns itself off, and can't be used for the server you're connected through.
- TunRay for Linux, as a deb, an rpm and an AppImage for x86_64 and arm64. The packages have all three modes, the kill switch and OpenVPN. The AppImage has App ports and Whole PC, since VPN mode needs a service that only a package can install. [docs/linux.md](docs/linux.md) covers it.
- TunRay for macOS 13.3 and later, one app for Apple silicon and Intel, with all three modes, the kill switch and OpenVPN. So far it has only been run on GitHub's test machines. [docs/macos.md](docs/macos.md) covers it.
- **Settings › Automatic switching** decides where TunRay may move when it changes the server by itself: any country, the same country or only the ones you list, countries to never use, and which groups. TunRay reads the country through a server before it moves there, since a name doesn't prove it.
- TunRay keeps WARP working by itself. It remembers what gets through on each network, keyed by a salted hash that never leaves the PC, and sets your WARP servers to it when you join that network again. When every server fails or a WARP connect fails, it looks for a new way in the background, at most once every 10 minutes per network, and shows a message when it finds one. A new network gets one look while you're disconnected, and the saved WARP is checked every 6 hours. Metered connections only get a look after a failure. It reuses the saved WARP keys and registers at most 2 new ones a day. **Settings › Keep WARP working on every network** turns it off, and **WARP settings…** shows when this network was last checked and what works.
- The WARP search tries what gets through on mobile networks in Iran: HTTP/3 on 162.159.198.2, 162.159.199.1 and 2606:4700:103::1 and ::2, on ports 8095, 1701, 4500, 4443, 8443, 500 and 443, mostly with the STUN opener. HTTP/2 tries random IPv6 addresses in 2606:4700:103::/64 with `www.chess.com`. WireGuard tries 54 ports and can start with a STUN opener too. HTTP/3 now gets 8 tries a round instead of 2.
- WARP over HTTP/3 can use any of those ports when set up by hand.
- **Test speed of working** above the server list measures every working server of the group you're viewing with one click, and Ctrl+K has it too (#21). Speed results are saved as each one lands.
- The server list keeps the group and tab you picked when you switch pages or restart the app, also after Windows shuts down while TunRay is open (#20).
- Real tests check that data flows. Through each server that answers, TunRay downloads 64 KB and uploads 32 KB, so a server whose data stops after the first few packets, the way filters in Iran slow servers they target, shows as failed instead of fast. When the check's address can't be reached through a server, only its delay counts. **Settings › Testing › Check that data flows** turns it off.
- A TLS or REALITY server that fails a test is tried again as it is and with the TLS split, and TLS servers also with F&F, all at once. The first that works is kept for that server on that network, used when it connects there, and shown as a **split** or **F&F** tag. Servers whose link sets its own split, and servers behind an entry server, stay as they are. **Settings › Censorship › Find a split that works on its own** turns it off.
- Test results are kept for each network. After this PC joins another network, the list shows what was last measured there, and the results of up to 8 other networks wait until it's back. Networks are told apart by the salted hash the WARP search uses, which never leaves the PC.
- **Check services** in the details panel opens Telegram, YouTube, Instagram and ChatGPT through one server and says which open, which refuse the server's country, and which don't open. It runs only when you click it.
- **Find a clean Cloudflare address…** in a server's menu helps servers reached through Cloudflare by their domain (TLS over WebSocket, gRPC, XHTTP or HTTPUpgrade). It tests the server at 96 random addresses from Cloudflare's published ranges, keeping its domain as SNI and Host, lists the 5 fastest that worked, and moves the server to the one you pick. A subscription's server keeps the address when the subscription updates. Servers behind an entry server, on ports Cloudflare doesn't serve, or at an address outside Cloudflare's ranges don't get the item.
- When Cloudflare doesn't answer a direct request for WARP keys, TunRay asks again with the TLS hello split before trying through the live connection. Some networks in Iran block WARP's sign-up by reading that hello.
- While an OpenVPN server connects, the line under it shows the step: trying address 2 of 3, signing in, or trying again after a refusal.
- When the server TunRay picked for you doesn't answer, it tests your other servers and connects to the next one that works, and a message says so. This covers **Connect** to the fastest server, in the window or with Ctrl+K, and connecting to the fastest server when TunRay opens. A server you pick yourself is never replaced. **Settings › Connection › Recover on its own** turns it off.
- **Send a device id** in a subscription's options, for providers that limit the number of devices (Remnawave and PasarGuard panels). TunRay sends nothing until you turn it on. When a provider asks for an id, the message offers to send one and try again. When your devices are used up, the message says that too.
- "Open in app" links from a provider's page can be pasted, such as `hiddify://import/…`, `clash://install-config?url=…`, `v2rayng://install-sub?url=…` and `sing-box://import-remote-profile?url=…`. TunRay adds the subscription inside.
- The servers page shows a subscription's traffic used and expiry date when you pick its group, with the provider's support link when the plan is near its end. A failed connect says when the plan ended or ran out of traffic.
- Searching the list by country finds servers whose name has a flag or a country code such as `DE`, in English and in your language.
- Hysteria2 with gecko obfuscation, and Hysteria2 links with `pinSHA256` or without a port, which means 443.
- mKCP servers with a seed or a header type, which Xray 26 reads in a new place.
- The import from v2rayN reads the layout current versions save, and its SOCKS, HTTP and WireGuard servers.

### Changed

- Iran's flag is three plain stripes, in the flag pictures and in server names.
- The WARP setup is quicker. Rounds of tries overlap, what worked on this network before goes first, the checks run at the same time, and a slow request for keys no longer holds up the other ways of getting them.
- While WARP is being set up, a picture shows every try leaving your PC and either stopping at your network or reaching Cloudflare.
- WARP comes first in **Add servers** and on the start page.
- Shortcut hints no longer sit on the buttons and the search fields. They show in tooltips, menus, the Ctrl+K list and Settings, and every shortcut works as before.
- The presets for Iranian, Chinese and Russian sites cover far more sites on other domains (187, 194 and 141 entries), from the v2fly domain lists. The Iranian preset also covers `.ایران` and the Russian one `.su`. A preset counts as one rule.
- Long lists stay quick: the app draws the rows on screen only and shows test results in batches. With an empty search, Ctrl+K lists the 8 fastest servers, and a search shows up to 50.
- The server list works with the keyboard alone: arrow keys, Page Up, Page Down, Home and End move, Shift extends the selection, Space adds a server to it, and the menu key opens its menu. Screen readers hear the server, its result and its place in the list.
- The traffic and health charts place points by time and show the top value and the time span.
- The narrow sidebar names the connection mode under its icon. Small text is at least 12 px, keyboard focus is marked in a neutral colour, and the app follows Windows contrast themes.
- Saving after a test or a setting change no longer holds up other work.
- When none of your servers answers, a message above the list offers to update your subscriptions, test again or set up WARP.
- When the window loses contact with the engine, the last known state turns grey instead of still showing as connected.
- Ctrl+K finds servers that haven't been tested or failed their last test too.

- When the live server stops answering, TunRay tests its whole group at once, up to 64 servers, and moves to the fastest that answers. While none does, it tries them all again every 2 seconds, and another group's server, WARP included, takes over only after 10 seconds without an answer from the group. Waking from sleep and changing networks work the same way.
- After a move to another group, TunRay first checks the old group after 5 seconds instead of 20 and goes back once it answers twice, 3 seconds apart.
- Speed tests can download 1, 2, 5 or 10 MB (#21).

- OpenVPN servers start faster. A refused sign-in is tried again after 2 seconds instead of 10. Three refusals used to take about 28 seconds. A connection the network resets counts as no answer. All addresses of a server are checked at once and the first to answer goes first.
- Moving from OpenVPN to another server in VPN mode no longer hangs for 2 to 3 minutes when Windows holds a broken adapter. A switch gives up after the second try and goes back, and only Xray's own adapter is checked. When the adapter waits for a Windows restart, TunRay says so at once.

### Fixed

- When your server stops answering, TunRay no longer moves to a server that shows sites your own country, WARP included. **Never switch to my own country** is on by default and can be turned off.
- Server names with `SS`, `CF` or `LA` no longer count as South Sudan, the Central African Republic or Laos.
- VPN mode waits up to 12 seconds while Windows still checks the adapter's new address. Before, it could stop with "Windows has no route to 1.1.1.1 through the VPN adapter", as seen on a Windows 7 PC.
- A subscription downloads even when Windows can't find its address. TunRay then looks the name up at Cloudflare and Google.
- A WARP setup you run again, or a WARP server you change by hand, stays as you left it. Before, TunRay could put back the connection it remembered for that network after the next restart or network change.
- A trusted certificate can be replaced when the server changes it: the server's menu shows **Trust a new certificate…** while you're not connected to it. Only pins you set through TunRay can be replaced, never one the provider's link brings.
- **Replace** in Settings › Backup saves your current list as a backup in Downloads first, so restoring that file undoes it. The `.bak` files it kept before were overwritten by the next change.
- Subscription options open on the saved values each time, not on edits you cancelled.
- Add servers › WARP no longer shows a failed look TunRay took on its own as if you had run it.
- Removing failed servers after a test removes only the ones that failed in that test. Before, servers that had failed earlier went too.
- Two subscriptions with the same name in v2rayN or NekoRay stay apart. The second gets a number, so updating one no longer removes the other's servers.
- Renaming, editing or removing a subscription while it downloads is kept.
- A slow server whose test download is still arriving is no longer marked as failed.
- Hysteria2 links with both port hopping and obfuscation connect. Before, the port hopping was applied in a way that broke the obfuscation.
- Holding <kbd>Del</kbd> no longer removes a server. It takes a second press.
- **Check a site** on the Rules page matches IPv6 ranges and names in other scripts, and rules for names such as `пример.рф` reach Xray in the form connections use.
- Persian texts use the same digits as the numbers next to them.
- **Test this server** no longer stays on "Testing…" when the test couldn't start.
- When TunRay changes the server by itself, a slow connect gets up to 2 minutes. Before, it gave up after 30 seconds, which is too short for some OpenVPN servers.
- The tray no longer says you're connected after the engine has stopped.
- While the kill switch blocks the internet, the sidebar's main button connects and a separate one turns the block off.
- The server panel keeps its sign-in row once a password is saved, so it can be changed there.

## [0.2.11] - 2026-12-17

### Added

- When the live server stops answering, TunRay now races it against up to 5 likely stand-ins and moves to one that answers, instead of reconnecting the same server first and then trying others one after another. Servers in the same group go first, led by those with the same account and TLS name or REALITY key, since sites are more likely to see the same exit. Other groups' working servers come after. If only the live connection got stuck and the server still answers from a fresh connection, it starts afresh on the same server. A stall is also noticed from the live traffic within about 2 seconds, when apps keep sending and nothing comes back from the server, not only from the 30-second check. It never gives up: while nothing answers, it checks again every 10 seconds, then every 30, each round with stand-ins it hasn't tried yet, and starts over once all have had a turn. One failed test no longer rules out a server of the group. It runs with **Recover on its own** on, which stays the default.
- The sidebar shows the live download and upload speed above the mode switch, with a chart of the last 40 seconds and what was received and sent since connecting.
- Cloudflare WARP with one button. **Add servers › WARP › Set up WARP** gets WARP keys for this PC, tries many addresses, ports and site names over WireGuard, HTTP/2 and HTTP/3 on your own internet line, connects again with the best ones, checks them by sending data, and adds what works to your list with the best one picked. You can close the panel while it looks. A WARP server that stops connecting offers **Find what works**, which looks again and updates it. It took 21 to 42 seconds in 8 runs on a filtered home line in Iran and found a working connection each time. The result says that sites see Cloudflare's IP address but still your country.
- WARP set up by hand, over MASQUE with a TLS name of your choice such as `chatgpt.com`, on HTTP/2 over TCP or HTTP/3 over QUIC, or over WireGuard on any of 14 ports. It can use WARP's usual IPv4 or IPv6 address or any other. HTTP/3 can start like a call (STUN) and WireGuard with random packets, for networks that cut what they recognise. **WARP settings…** in the server's menu changes these later. If Cloudflare's registration is filtered, connect to a server first and TunRay asks through it. It runs on the bundled Xray.
- **New IP** gets another IP address from WARP with one click. It's in the sidebar, on Overview, in the server's menu and in the command palette while a WARP server is connected. It skips the addresses you had last and shows the new one. The country stays the same. WARP over WireGuard already changes the address by itself, and TunRay says so.
- A WARP connection over MASQUE that gets no answer is started afresh up to 4 times, since it can fail at random on filtered networks and never recovers by itself.
- The connected server's panel shows the flag of the country its traffic comes out in, with the IP address and country sites see. Press the address to copy it. TunRay reads them from Cloudflare through the server after each connect. With WARP over WireGuard, which changes the address by itself, it shows the country only.
- OpenVPN configs can have comments after an option, `setenv opt` settings, `setenv UV_…` values for the server, and a sign-in file picked together with the config.
- **Reduce motion** in **Settings › Appearance** turns the animations off.
- An entry server for a subscription, which some apps call the previous proxy. In a subscription's **Options…**, pick a server from your list, such as a WARP server, and its servers are reached through that one. This gets past providers that turn away addresses from your country. Tests, speed tests and connects all go through the entry server. WARP servers and entry servers in VPN mode need the TunRay service from this version.

### Changed

- Closing the window now quits TunRay and disconnects, instead of keeping it in the tray while connected. Nothing of TunRay runs after that: the engine, the VPN-mode service and every core stop with the app.
- The VPN-mode service no longer starts with Windows or keeps spare Xray processes waiting. The engine starts it when you use VPN mode, and it stops about 10 seconds after the app is gone, or 35 seconds if a session was still running. While a session runs it starts at boot, so a crash or power cut is still put right after a restart.
- Switching servers in App ports and Whole PC changes the running Xray in place: the local ports stay open, and apps' connections through the old server are reset so they reconnect through the new one. In VPN mode the adapter, its routes and DNS stay up, and the service changes the server inside the running Xray, so apps don't see the network change. A server that doesn't answer leaves the connection on the old one. Hysteria2, WireGuard and OpenVPN servers still start afresh. In a test on this PC, a change of server and local ports in a running Xray took 696 ms and a download through it finished across the change.
- Settings apply to a live connection without reconnecting: local ports, the password for them, sharing with other devices and the Windows proxy change in the running Xray, mux and the TLS split dial the server again inside it, and the kill switch turns on or off in the running VPN mode. The log level applies at the next connect.
- The background retest is on by default, every 15 minutes, also for existing settings that had it off.
- Settings, Rules and Activity open on the last known settings instead of waiting for the engine each time, and a change shows at once instead of greying out every control until the engine answers. **Start with Windows** and **Show speed in the tray tooltip** no longer appear a moment after the page.
- Speed-test buttons and menus no longer show the test size. It stays in **Settings › Testing**.
- Option switches such as Language, Theme and Speed test size have equal-width options, each filled when picked.
- Activity holds its rows in place while the pointer is over them or a row's menu is open, and a pill shows how many new sites are waiting.
- After a test, the connected server stays at the top of the fastest-first list, and a **Re-sort** button shows when new results no longer match the order.
- A server's panel puts **Connect** first, with **Test this server** always below it.
- The narrow sidebar names the current server under the connection state, and the power button's tooltip names the server and mode. Settings sits right after Logs on every page.
- Rules' add row has controls of one height, and **Add rule** says why it's greyed out.
- Censorship options use plainer names: **F&F for Cloudflare servers** is now **Stronger split for Cloudflare servers**, and the `unsafe` fingerprint is **No disguise**.
- Lists such as **Entry server**, the WARP port, the TLS fingerprint and the group filter are drawn by TunRay in its own theme, instead of by Windows. WARP servers come first under **Entry server**, with their delay.
- Removing a server or a subscription from its menu takes a second press.
- When another VPN is on, its details open beside the sidebar, and the narrow sidebar has a menu to change who uses the connection.
- With several servers picked, the right-click menu tests, speed-tests or removes all of them.

- After a drop, sleep or a network change, TunRay reconnects within the same group first, also with servers that failed their last test. A server from another group takes over only when nothing in the group answered for about 8 seconds and more than one try. TunRay then keeps checking the group and goes back once it answers twice in a row.
- An OpenVPN server that refuses the sign-in without a reason gets up to 3 tries, and one that says to try later is waited for. When a server does say why, the message shows it.
- The connected server shows one ping everywhere, from its delay test. The sidebar, Overview and tray showed the time of the first check instead, which includes setting up the connection and reads several times higher.

### Removed

- The line under the sidebar's mode switch that described each mode.

### Fixed

- VPN mode keeps trying for up to 3 minutes when Windows refuses to add its adapter (problem code 0x1F), instead of failing after two tries. On one PC this followed a tunnel adapter closing (TunRay's own OpenVPN adapter, or another VPN's). It usually cleared by the next try, twice lasted about 1.5 and 2.5 minutes, and meanwhile broke other apps' tunnel adapters too.
- Every animation plays whatever Windows is set to. Toasts, the WARP setup, the update progress and a few others stood still when animations were off in Windows.
- Disconnecting with the kill switch on no longer shows **Traffic blocked** for a moment, as if VPN mode had dropped.
- Connecting in VPN mode is quicker: the last session's adapter is cleared away after a disconnect instead of at the next connect, and the window no longer waits for settings to be written to disk.
- **Connect**, **Disconnect** and every page in the sidebar stay in view in short windows.
- Buttons' drop-down menus no longer put an invisible layer over the window while they are open, so a menu can't keep the rest of the app from taking clicks, as was reported after removing a subscription.
- After a subscription is removed, the keyboard stays in the list instead of losing its place.
- Settings say what's wrong with a port, an update interval or a TLS split value they don't accept.
- A subscription whose provider has no servers at the moment can be added. TunRay saves it and tries again every 5 minutes, instead of refusing it.
- When a subscription's provider answers with an error, TunRay shows the provider's own words, such as "Subscription temporarily unavailable". Before, a blocked route could hide that answer behind "The server closed the connection during the handshake". The subscription's address no longer appears in the message or the log.

## [0.2.10] - 2026-12-09

### Added

- **F&F for Cloudflare servers** in Settings › Censorship, off by default: two chained splits of the TLS hello, Go's own TLS (`unsafe`) and a fixed list of 13 cipher suites, with the values PattN and Free-Configs publish for Cloudflare-fronted servers on Irancell-type networks. It applies to TLS servers over TCP whose link brings no splits of its own, in tests, App ports, Whole PC and VPN mode, on the bundled upstream Xray. Xray's config check accepts it, and its second split, Go's own TLS and the cipher list passed a live connection to a local Xray TLS server. The first split starts with an empty TLS record, which that Go TLS server refused, so it hasn't been run live end to end, and a server running Xray's TLS itself may refuse it. Not run on a filtered network.
- Links and Xray configs keep their own splits (`fm`), cipher suites (`cs`) and curves (`cp`), as PattN, PattNG and Free-Configs write them, and pass them to Xray. Only fragment masks with known settings are used. A link's own splits win over F&F and over Split the TLS hello. A fragment mask on an Xray config's own outbound is no longer noted as dropped.
- Go's own TLS (`unsafe`) as a default TLS fingerprint. A REALITY link that asks for `unsafe` gets Chrome, since Xray refuses it for REALITY.
- VPN mode refuses to start with F&F or a link's own splits or cipher suites on a service older than this version, with a reason and a next step in all four languages, instead of starting without them.

### Fixed

- VPN mode gave no working connection through some servers that test fine and work in App ports, Whole PC and other apps: every name lookup through the server timed out. VPN mode now asks two resolvers through the server at once, DNS over TCP to `8.8.8.8` and DNS over HTTPS from `dns.google`, instead of four DoH servers, and takes the first answer. Behind OpenVPN it asks `8.8.8.8` over TCP and `1.1.1.1` over HTTPS. Cloudflare is no longer asked for Xray servers, and lookups to `8.8.8.8` are plain DNS after the server, which it and the networks after it can read. Settings › Privacy now names only Google DNS for Xray servers. Run live on a clean Windows 11 PC through one Xray server, where names resolved through the server and sites loaded.
- Before VPN mode goes live, the service now looks a name up through the server the way apps' lookups go. After a recent passed test, and for an OpenVPN server behind Xray, this runs right after going live. A server that answers but can't carry lookups stops the start or VPN mode with "Name lookups through the server failed" and a next step in all four languages, instead of staying live with no sites loading.
- While VPN mode is on, server tests also look the test address's name up through each server, so a server VPN mode can't use no longer shows as working. Its reason says App ports and Whole PC may still work, and the automatic removal of failed servers after a test keeps it.
- When VPN mode's adapter doesn't come up, or Xray fails to set it up, the service now tries the same start once more without IPv6 on the adapter. If that works, the adapter gets no IPv6 until the service restarts. IPv6 outside the adapter is blocked then, and names are looked up for IPv4 only. The adapter also gets no IPv6 from the start when Windows' DisabledComponents setting turns IPv6 off or IPv6 can't be used on this PC. Since 0.2.9 the adapter has an IPv6 address, and Xray stops the whole start when Windows refuses it. Not run live yet.
- VPN mode no longer gives up after 8 seconds while Wintun is still creating the adapter, and a start after a failed or cancelled one waits up to 8 seconds for the old adapter to go. Xray reuses an adapter of the same name if it's still there.
- When another VPN is connected and VPN mode fails on this PC, because the adapter didn't come up or carry traffic, Windows sent traffic past it or Xray stopped while setting it up, the message now names that VPN. It says to disconnect it or turn off its firewall or kill switch, or to use App ports or Whole PC, in all four languages. Before, only a failure where traffic didn't pass through the adapter named it. Not run live yet.
- "Xray's VPN adapter did not come up" now says what was seen: Windows never listed the adapter, it stayed down, it got no IPv6 address, or Xray stopped while setting it up, with what Xray said. Wintun's normal "Failed to find matching adapter name" line no longer shows up as the reason.
- An OpenVPN server that takes the sign-in but passes no traffic now fails with "OpenVPN signed in, but no traffic passed through its tunnel" and a next step in all four languages. Before, it read as a fault on this PC, or behind Xray as "The server closed the connection during the handshake". When a check through OpenVPN fails, a TCP handshake from the tunnel's own address tells the two apart. A firewall's refusal is still reported as one, and when another VPN is connected the message names that VPN instead. Not run live yet.
- TunRay installed on a Windows without the Visual C++ Redistributable couldn't start its VPN-mode service, engine or window, since they needed `vcruntime140.dll`. They now carry the C runtime themselves.
- If the engine stopped and restarted while VPN mode was on, the window showed Not protected with no Disconnect button, while the tunnel and any kill-switch block kept running in the service. The new engine now takes the session over by connecting to the same server again, with any block kept in place meanwhile, or turns VPN mode off when that server or VPN mode is gone.
- After Disconnect with the kill switch on, the window could keep saying Traffic blocked while nothing was blocked. The service sent a last status that the app read after the reply to Disconnect, and could drop status updates when the app was slow to read. It now never drops them, and the app asks the service again a moment after any block.
- In VPN mode through a server that can't reach IPv6 sites, Chrome showed ERR_CONNECTION_CLOSED for every site while Firefox and other apps worked. Since 0.2.9 the adapter had IPv6, so Chrome picked IPv6 addresses and the server dropped them. The adapter now gets IPv6 only for a server that reached an IPv6 site earlier in the service's run. TunRay checks that in the background after each connect, so the next connect to such a server has IPv6. IPv6 outside the adapter stays blocked.
- Switching servers in VPN mode, above all right after a start failed or was cancelled, could hang for 15 s and then fail with "Xray's VPN adapter did not come up: Windows didn't list it within 15 s", or with "Timed out waiting for device query" and "Failed to setup adapter (problem code: 0x1F)", even on a healthy server. Xray makes its adapter as the same Windows device every time, and a new start made it while the last one's device was still going away, or just as TunRay removed it. Each Xray start now waits for that device to be gone, removes leftover and broken TunRay devices and waits for that too, and tries once more after an adapter failure. A broken device is noticed after about 4 s instead of Wintun's 15 s. In a Windows 11 VM, switching with the new build still worked and the old build didn't show the fault, so the fix isn't confirmed on a PC where it happens.
- In a window under 1180 px wide, server names were cut short to make room for the tags, worst with the Speed column showing. Names now keep at least 150 px, and the tags give way first.

## [0.2.9] - 2026-12-07

### Added

- A kill switch for VPN mode, off by default, in Settings › Connection. While it's on, apps can only reach the internet through VPN mode, from the moment you connect until you disconnect. If VPN mode drops, the window and tray say "Traffic blocked" and TunRay keeps reconnecting. Disconnect, leaving VPN mode or Quit lifts the block, and so does the TunRay service stopping. The local network stays reachable unless you turn that off. It can't be used while another VPN is connected, and it hasn't been run live on a PC yet.
- While the kill switch is on, the TunRay service looks up server names over HTTPS from Cloudflare and Google, since Windows lookups are blocked. Tests that fail while traffic is blocked aren't saved, so a working server can't be removed as failed.
- Failure messages caused by this PC, such as a taken local port, a firewall, another VPN's routes, the VPN-mode service or an OpenVPN sign-in, now say what happened and what to do next, in all four languages. A taken port comes with a button to Settings › Local ports.
- If Windows shuts down while Whole PC is on, the previous proxy setting is put back at your next sign-in to Windows, even if TunRay doesn't start then. It does nothing while TunRay is running.
- An OpenVPN server running on its own in VPN mode must also get Windows to route traffic into its tunnel before VPN mode goes live. If another VPN's routes win, the start fails with "OpenVPN connected, but Windows doesn't send traffic into its tunnel" instead of showing connected.
- Troubleshooting covers Store apps and WebRTC in Whole PC mode, and the new messages.
- The window opens where you left it and at the same size, also after it was closed to the tray, and opens maximized if you left it maximized. If that place is gone, for example after unplugging a monitor, it opens centred, and a change in the monitor's scale resizes it to match (#18).
- Global shortcuts in Settings › Keyboard, off until you set them: one connects or disconnects and one shows the window. They work while another app is in front or TunRay is in the tray. Keys another app already holds are refused with a message.
- The tray menu has Connect or Disconnect, a Connect to list with up to 5 recent and the 3 fastest servers, and a Mode list. Picking VPN mode there opens the window and turns it on in the window, so Windows prompts and messages show. If a connect started from the tray fails while the window is out of sight, a notification says so.
- A download speed test, so a server that answers but is throttled stands out (#16). Select servers and click Speed, or right-click a server and pick Test download speed. Results show in a Speed column you can sort. Test speed on the Overview, or Test this connection's speed in Ctrl K, measures the connection in use. Servers are measured one at a time, and only when you ask. Settings › Testing sets the size (5, 10 or 25 MB), the time limit and the address. The default address is Cloudflare's speed test, which TunRay contacts only when you run one. OpenVPN servers can be measured only while connected. `vpnctl speed` runs the same test from the command line.
- A light theme, and a choice of System, Light or Dark in Settings › Appearance and in Ctrl K. System is the default and follows the light or dark setting in Windows, so TunRay opens light after this update if Windows is set to light.
- A Censorship section in Settings for networks that filter your servers. **Split the TLS hello**, off by default, sends the start of each TLS or REALITY connection over TCP in small pieces, in every mode, with the packets, piece size and pause you choose. **Default TLS fingerprint** picks the browser TLS servers see TunRay as when their link names none. It is filled in only when a config is built and never saved to the server. Changing either while connected reconnects once. In VPN mode the split needs the service from this version, and an older one stops the start with a message.
- Hysteria2 port hopping. Links with a port list in the address (`:443,20000-30000`) or in `mport` import instead of being skipped, change port every 30 seconds or as `hop-interval` says, and are tagged **port hopping** in the list. The port list is part of the server's id, so a Hysteria2 link imported before with `mport=` comes in as a new server.
- Trust certificate, for servers with their own certificate whose links say `insecure=1`. Right-click one and pick **Trust certificate…** to see the SHA-256 of the certificate it shows. On yes, TunRay pins it as the server's `pcs`, so Xray accepts that certificate and no other, and tests the server again. A subscription update keeps the pin while the provider's link still says `insecure=1`. It reads the certificate with one direct connection to that server. Servers over TCP only, so Hysteria2 links still need `pcs`.
- Share a server as a link or a QR code. Right-click it and pick **Copy link** or **Show QR code**, or select several and use the same items or the selection bar's copy button. The QR code window shows one server at a time and can copy the image. OpenVPN servers have no link and are left out with a note. Links and codes hold the server's password, and the window says so.
- Xray JSON configs import: one config, a list of configs as JSON subscriptions serve them, or a single outbound, pasted, opened as a `.json` file or from a subscription address. Each server outbound becomes a server named after the config's `remarks`. A TLS fragment or a chain through another server can't be kept, and TunRay says so in Logs.
- SOCKS5 and HTTP proxy servers. SOCKS5 comes from `socks://` (v2rayN's form) and `socks5://` links and from Clash, sing-box and Xray configs. HTTP proxies, with or without TLS, come from those configs only, since a pasted `http://` address is a subscription. HTTP proxies carry no UDP, and the server's details say so. Proxies over WebSocket or another transport are skipped. SOCKS servers share as `socks://` links, and HTTP proxies have no share link. In VPN mode both need the service from this version, and an older one stops the start with a message.
- `.ovpn` files that name separate certificate or key files (`ca ca.crt`, `tls-auth ta.key 1`) import when you pick or drop those files together with them. TunRay puts the files inline, reads only the files you picked and only names without a folder, up to 64 KB each. Before, these configs were refused.
- **Edit link…** in a server's right-click menu changes the server through its link. It keeps the server's name, group and place in the list, clears its old test results and tests it again. A link that matches another server is refused, and the server in use has to be disconnected first.
- Backup and restore in **Settings › Backup**. **Save a backup** writes your servers, subscriptions, rules and settings to one JSON file in your Downloads folder. **Restore from a file…** adds what you don't have yet, or replaces your servers, subscriptions and rules after asking, and can take the file's settings too. The file holds server passwords and keys in plain text, like share links, and the window says so. OpenVPN passwords, the local-port password, test results and the connection mode are left out. A backup from a newer TunRay is refused, and a restore changes nothing until the whole file has been checked.
- **Options…** in a subscription's menu sets a User-Agent for it, for providers that send a different list to each app, and a name filter: a regular expression, case ignored, that keeps only matching servers, or with a leading `!` drops them. The dialog shows how many servers in your list the filter keeps. A filter that leaves nothing makes the update fail and keeps your servers.
- Live traffic on the Overview: download and upload speed, the data used since you connected and a chart of the last minute. **Show speed in the tray tooltip** in Settings › Connection, off by default, adds the speed to the tray tooltip. TunRay reads it once a second from a counter Xray serves on 127.0.0.1, only while the Overview or the tooltip shows it. Any program on the PC, under any account, could read that counter, in every mode. OpenVPN servers aren't counted, VPN mode needs the service from this version, and it hasn't been run live in VPN mode yet.
- **Retest in the background** in Settings › Testing, off by default, tests the live server's group every 15, 30 or 60 minutes while connected, at most 200 servers and 4 at a time. **Move to a much faster server**, also off, then switches when another server answered at least twice as fast and 150 ms sooner, never within 10 minutes of the last connect or switch, and never while a speed test runs or the kill switch blocks. A test you start takes over a background run, and a background run never removes servers. It doesn't check for a metered network.

### Changed

- VMess links read the gRPC and XHTTP mode, the mKCP seed, `authority` and `allowInsecure` the way v2rayN writes them. These are part of a server's id, so a VMess server whose link sets one comes in as a new server at its subscription's next update. Text fields such as `pcs` are now kept without JSON quotes, so a pinned certificate in a VMess link works.
- With a narrow server list, the selection bar shows its buttons as icons without labels, so it stays inside the list.
- Servers whose links say `insecure=1` now fail their test or connect with a reason saying Xray no longer allows that and what to do, instead of a plain certificate error.
- The tray menu, its tooltip and TunRay's Windows notifications are in the language picked in the app. Before, they were always in English.
- Connecting checks the server with one request instead of two, so a start without a recent test is a little faster. The time shown after connecting now comes from that one request. Server tests still count the faster of two.
- Switching away from or turning off an OpenVPN server waits at most 1.5 seconds for OpenVPN to tell the server it's leaving. Configs with `explicit-exit-notify` made it wait up to 4 seconds.
- VPN mode connects faster. It goes live as soon as the adapter is up and the server answers, then checks lookups and traffic through the adapter while you're already connected. If it then fails, TunRay goes back to the server you were on. Next to another VPN, or when switching from App ports, TunRay still checks everything first so the running connection can stay.

### Fixed

- When the engine loses its link to the VPN-mode service, VPN mode no longer shows Off while it is still running. The app shows "Checking VPN mode…" and asks the service again for up to 30 seconds, then shows Off with a message only if VPN mode really stopped.
- A restarted Xray is now only reported as running once it listens on its port. A restart that couldn't start counts as another stop, so a core that keeps failing ends the connection with a message instead of showing connected without working.
- Cancelling an OpenVPN connect, or picking another server while it connects, now deletes its sign-in file and removes the route to that server at once. Before, they stayed until another OpenVPN connection ended or the service restarted.
- A start right after a cancelled OpenVPN connect waits until its lookup rule is gone, so the next server's name isn't looked up through 1.1.1.1 on networks that block it.
- When Xray's adapter can't come up in front of OpenVPN, OpenVPN starts on its own at once. Before, TunRay finished a first OpenVPN connect, threw it away and connected again.
- Switching from a server that stopped answering no longer waits up to 3 seconds for name lookups through its tunnel.
- A start right after one that failed before anything was launched, for example a missing password or a failed lookup, no longer waits a second for an adapter that was never made.
- The check that runs after going live now stops when you switch or turn VPN mode off. It could show the old server's time on the new one and log a pass for a connection that had already ended.
- A server that fails its check after going live is looked up again on the next try, so a server whose address changed isn't tried at the old one again.
- The OpenVPN tunnel check tries both test addresses at once, so a server that filters them costs up to 3 seconds less.
- The first VPN mode connect after the service starts no longer waits for Windows to create Xray's process.
- Stopping an OpenVPN connection no longer ties up one of the service's two worker threads while Windows removes the lookup rule.
- OpenVPN servers given by name start about 2 seconds sooner when you switch to them. TunRay looks the name up while the previous connection still runs and remembers the answer for half an hour, since Windows answers slowly for a moment after a connection ends.
- A VPN mode start right after one that failed or was cancelled no longer hangs for 15 seconds with "VPN adapter did not come up". TunRay waits until Windows has removed the old adapter.
- OpenVPN servers that push an option this PC can't use (for example `tcp-nodelay`) now connect. OpenVPN skips such an option and goes on, but TunRay used to stop it with "Options error: ... ([PUSH-OPTIONS])".
- OpenVPN servers that finish with "Initialization Sequence Completed With Errors" now connect when traffic passes, as in other OpenVPN apps. Before, TunRay waited 30 seconds and gave up.
- OpenVPN tries a server with one address twice before giving up, so one lost first packet on a busy network no longer fails the start.
- A VPN mode start that failed while the PC was busy, for example just after waking, now shows the real reason instead of "config check timed out", and no longer blames the server.
- VPN mode now works with servers given by a domain name. TunRay looks the server up before the adapter comes up and keeps that address, so the connection no longer drops right after going live. Before, the server's own name was looked up through the tunnel it carried, and new connections stopped working once Windows cleared its DNS cache.
- A VPN mode start right after one that failed or ended no longer fails with "already up in another process" while Windows is still removing the old adapter.
- An OpenVPN server that refuses the sign-in now fails at once, without waiting for Xray's adapter. The log now shows the server's refusal and any reason it gave, instead of an unrelated TLS line.
- A failed or cancelled OpenVPN start no longer leaves a Windows rule that sends every lookup to 1.1.1.1. Before, other servers could fail to connect afterwards on networks that block 1.1.1.1. TunRay also removes such a rule when it starts.
- OpenVPN keeps the server's address when it reconnects on its own, so a server given by name no longer gets stuck reconnecting through the tunnel that's down.
- Recovering a connection that stopped answering now checks the server before saying "Reconnected", and moves on to other servers when it fails.
- Problems on this PC during or after a VPN mode start (the adapter, a firewall, the Wintun driver) are no longer blamed on the server or marked as the server failing.
- When VPN mode fails and TunRay goes back to the previous server, it waits until the check of your network has finished, and doesn't go back if you picked another server meanwhile.
- If the sign-in of an OpenVPN server can't be prepared, the VPN mode connection that's running stays on instead of being restarted.
- VPN mode now carries IPv6 too. TunRay's adapter gets its own IPv6 address, so IPv6 follows the VPN routes into the tunnel instead of leaving through Teredo outside it, where connections hung. Windows still tries IPv4 first for names that have both. This hasn't been run live on a PC yet.
- In VPN mode, Xray answers lookups of `dns.google` and `cloudflare-dns.com` from their fixed IPv4 addresses, so apps that look them up never wait for a lookup or try IPv6.
- A VPN mode connection that misses its check after going live is checked again with the same Xray while the server still answers, until 30 seconds after the check began, instead of being torn down and restarted. The first handshakes through a server after a cold start can take a few seconds. A server that doesn't answer still fails.
- Hysteria2 servers failed in VPN mode while they worked with App ports. Their UDP packets could follow the VPN routes back into the tunnel, so TunRay now adds a route to the server through the real adapter while VPN mode runs and removes it when VPN mode stops. Without the kill switch, other traffic to that server's address also leaves outside the tunnel while VPN mode runs. This hasn't been run live on a PC yet.
- Xray's "Unables to find local process name" line, logged for every connection an app rule can't match to a program, now shows in Logs once every 10 minutes.
- A VPN app that runs in the background while disconnected, such as Mullvad, no longer counts as another VPN. A VPN counts once its adapter has an IPv4 or IPv6 address that isn't link-local.

## [0.2.8] - 2026-12-05

### Changed

- Error messages now stay on screen until closed or for 12 seconds, keep their line breaks, and show the technical details in a box you can expand, copy or open in Logs. Failures that start on this PC say so instead of blaming the server.
- The sidebar gives each item more room, and on a short window all items shrink to fit instead of scrolling.

### Fixed

- VPN mode now waits while Xray is still setting up the TunRay adapter. Before, a connect could fail after 8 seconds with "Xray did not open port" when Windows was slow to ready the adapter.
- When Xray can't start, the error now says why, in Xray's or Wintun's own words, instead of giving only a port number or an exit code.
- If another app grabs the local port TunRay picked before Xray can use it, the connect now fails with the real reason instead of looking connected and breaking a moment later.
- A server list, settings or subscriptions file that TunRay can't read, for example after a power cut, going back to an older version, or another app locking it, is now left as it is and kept as a copy. TunRay won't save over it until it's fixed and TunRay restarts, and says so the first time it skips a save. Before, the next save erased it.
- TunRay now writes its data files safely: each save is flushed to disk before it replaces the old file, the previous version is kept as a .bak file, and a broken or missing file is restored from it. A failed save, for example on a full disk, now shows a message instead of being ignored.
- Whole PC now picks a new local port when another app has taken the old one. Before, it kept failing until TunRay was restarted.
- VPN mode now counts as on only once the TunRay adapter has its address and Windows routes traffic into it. Before, a quick start went live as soon as the adapter was up, and another app's more specific routes could send traffic around the tunnel unnoticed.
- When the name lookup through VPN mode fails, the error now says so, apart from traffic that fails after the lookup.
- A local port counts as Xray's only when Windows confirms Xray is the app listening on it.

## [0.2.7] - 2026-12-04

### Added

- Cancel a connect at any point. The Connect button turns into Cancel while it runs, and the half-started connection stops at once.
- App rules. Send a whole app direct, through the server, or block it. Pick one from the apps running now or browse for its `.exe`, or type a name such as `Telegram.exe`.
- The app picker in Rules shows each running app's icon and name, and searches by name, file and folder.
- Release files come with a signed build attestation. Check one with `gh attestation verify <file> -R Mahan-Imanian/tunray`.
- `vpnctl test` and `vpnctl connect` take `--url` to use a different test address.
- `benchmarks/` has scripts to repeat the client benchmark on your own PC.

### Changed

- Rule changes now reach pages that are already open. TunRay resets the connections a change moves, so they reconnect on the new route instead of waiting for a reconnect. IPv6 and QUIC connections keep their old route until they close.
- OpenVPN servers in VPN mode connect in about the time of OpenVPN's own handshake. Xray starts alongside OpenVPN instead of after it, and the connection goes live before its last check.
- An OpenVPN server that never answers now fails after about 8 seconds instead of 30.
- Switching servers is faster in every mode, and App ports stay on until VPN mode is up.
- Servers keep their place in the list when you connect or switch. They only move after a test or when you change the sort.
- A server is only marked failed when a second, calmer try fails too. A busy round of tests or a VPN-mode switch in the middle of one no longer fails servers that work.
- Cancel and Disconnect show Not protected the moment you click, and the connection behind it stops at once.
- Settings › Privacy now says that in VPN mode, website names are looked up through your server by Google and Cloudflare DNS, or by 1.1.1.1 for OpenVPN.
- Settings › Privacy now says that subscription providers can see your own IP address, because updates try every route at once.

### Fixed

- Changing a rule while connected no longer disconnects you. Rules now apply to the running connection in well under a second, and only a failed update falls back to a reconnect.
- Reconnecting in VPN mode after an OpenVPN server no longer fails while Windows is still removing the old adapter. TunRay waits until it's gone first. Switching between other servers doesn't wait, as before.
- Websites open again behind OpenVPN servers in VPN mode. TunRay's own DNS lookups went in a loop there and timed out.
- Sites that were blocked before you connected no longer fail with `ERR_SSL_UNRECOGNIZED_NAME_ALERT`. TunRay clears the Windows DNS cache when VPN mode starts and stops, so old answers from your provider aren't reused.
- Saving settings no longer drops a VPN-mode connection, and a mode switch made while connecting applies to the server being connected.
- When a connect fails on this PC, for example because a port didn't open, the notice says so instead of calling the server blocked or offline.
- TCP OpenVPN servers with a tls key are no longer marked failed when they don't answer the test's hello. They're timed by the TCP connect, as in 0.2.6.
- Connecting no longer replaces a server's tested delay with the slower first check through the new tunnel, so an OpenVPN server's 100 ms ping no longer turns into about 1000 ms.
- Cancel now always stops a VPN-mode connect. The link to the service could drop while it was busy, and the stop then never arrived.
- The app picker in Rules no longer scrolls when the mouse moves over it.
- `.ovpn` files that write the protocol as `udp-client`, `tcp-server` or similar now import. They failed with "bad protocol associated with host".
- `.ovpn` files for servers that still use Blowfish (`BF-CBC`) or other old ciphers now connect. TunRay loads OpenSSL's legacy provider for them.
- OpenVPN servers that use tls-auth, tls-crypt or tls-crypt-v2 now get a real ping over UDP and TCP. TunRay signs or encrypts the hello with the config's own key, so the server answers it.
- Asking for a test while one is running, for example right after an import, now adds those servers to the running test instead of failing with "A test is already running".

## [0.2.6] - 2026-12-03

### Fixed

- Settings showed a large empty gap between the title and the control in "Test address" and "Windows proxy exceptions".

### Changed

- TunRay checks for updates a few seconds after it opens, and again when you open its window after more than an hour, instead of waiting a minute after start and then every 6 hours. The 6-hour check stays.
- The Privacy list in Settings is easier to read, with one point per row.

## [0.2.5] - 2026-12-02

### Added

- OpenVPN servers. Drop `.ovpn` files on the window, open them from the new Config file source in Add servers, or paste their text. They run in VPN mode through a bundled OpenVPN 2.6.23 on TunRay's own Wintun adapter. Options that run programs, read or write files, or take control of OpenVPN are removed on import and listed, and the service checks the config again before every start. When a server needs a username and password, TunRay asks once and keeps them encrypted with Windows DPAPI.
- An OpenVPN server connects in about 2 seconds in VPN mode. Lookups go straight to the tunnel's DNS server, the tunnel address skips Windows' duplicate-address check, and OpenVPN sets the address through IP Helper rather than slow netsh calls.
- Tests ping OpenVPN servers too. The ping is how long the server takes to answer an OpenVPN hello, and the server shows as Online. After a connect, the delay through the tunnel replaces it.
- Older `.ovpn` files work with OpenVPN 2.6. A `cipher` the server needs is added to `data-ciphers` as the fallback, `ns-cert-type` becomes `remote-cert-tls`, and a certificate without its key (or a key without its certificate) is left out with a note instead of stopping OpenVPN.
- Several `.ovpn` files or QR screenshots can be dropped or opened at once, on the main window or in Add servers. They're added one after another and summed up in one message.
- About now credits Mahan Imanian as the creator, with a link to the creator's GitHub profile.
- THIRD-PARTY-NOTICES.md is installed with the app, and the OpenVPN source is attached to each release.

### Changed

- TunRay is now source available under the PolyForm Shield License 1.0.0 instead of GPL-3.0. You can still use, read, build and change it, but not use its code to offer a competing product. Versions up to 0.2.4 stay under GPL-3.0.
- Testing is about twice as fast. 20 working servers are tested in 81 to 120 ms instead of about 180 ms. TunRay notices Xray is ready within 2 ms instead of up to 35 ms, and with another VPN on, the fallback test through that VPN only starts for servers that haven't answered directly within 150 ms.
- Connecting or switching to a server that passed a test in the last 30 minutes takes about 0.1 s. TunRay goes live first and checks right after. If the check fails, it goes back to the server you were on, or disconnects, and says so.
- VPN mode starts and switches much faster. Windows could leave TunRay's adapter in an error state for about 15 s on each start (seen on Windows 10). TunRay now clears the leftover adapter first, which takes under 30 ms, and a recently tested server goes live in 0.5 to 1.5 s.
- Another connected VPN no longer stops VPN mode from trying. It goes through that VPN, and local-network traffic stays on the real adapter.
- The window opens straight on the right page once it has something to show, instead of blank or on a placeholder first.
- Dragging a file into Add servers switches to the matching source and lights up its drop area. A drop anywhere in that window imports and closes it.
- Messages are written in plainer words, and the warning about another VPN names it.
- The Servers, Rules, Activity and Settings entries in the sidebar use Heroicons.

### Fixed

- VPN mode failed on every server next to Windscribe and other IKEv2, SSTP, L2TP or PPTP VPNs, with "Your internet works, so this server is blocked or offline". TunRay didn't see those VPNs at all. It now recognises them, and when such a VPN's firewall blocks other adapters, it says so in about 15 seconds instead of failing each server for over a minute.
- With another VPN on, connecting no longer depends on test results saved before that VPN was on.
- VPN mode looked up names one DoH server at a time, so a new site could wait seconds and the log filled with "failed to retrieve response" errors. All DoH servers are now asked at once, each with a 4 s limit, and cached answers are served while they refresh.
- VPN mode could reconnect over and over with "answers again after the network changed", because recreating its own adapter counted as a network change.
- Dropping an .ovpn file or a QR screenshot didn't work in the installed app. The window took the drop before the page saw it.

## [0.2.4] - 2026-12-02

### Fixed

- VPN mode could fail with "The VPN-mode service isn't running" (seen on Windows 10). TunRay now asks Windows what is wrong with its service: a stopped service is started again without administrator rights, and otherwise the message says whether the service is missing, stopped with an error, or TunRay is installed outside Program Files, which VPN mode needs.
- The installer says so in a dialog when the VPN-mode service can't be set up, instead of only in its details log.
- Diagnostics reports show VPN mode as the mode, the service's state and whether TunRay is installed in Program Files.

## [0.2.3] - 2026-12-01

### Changed

- Much faster, measured side by side with v2rayN 7.25.6 on the same PC: testing 20 servers takes about 0.15 s instead of 4 s, connecting under 35 ms instead of about 0.3 s, and a switch leaves a 16–23 ms gap instead of about 50 ms. The details are in docs/benchmark.md.
  - Waiting for Xray to open its port no longer costs 500 ms: Windows retries a connection to a closed local port, so each check is now capped.
  - The engine keeps two Xray processes started and waiting, so connects, switches and tests skip the 250 ms Windows takes to start one.
  - With another VPN on, the fallback test through that VPN runs at the same time as the direct one, so an unreachable server costs one timeout instead of two.
  - Servers on this PC or the local network are no longer bound to the real network adapter, which stalled them for about 3 s.
- Updates download in the background and install when you restart. An Update button appears next to the TunRay name and a Restart to update item in the tray once a version is ready; TunRay restarts into it in a few seconds and reconnects to the server you were on. Settings › About shows the download, what's new and the Update automatically switch. The update dialog is gone.
- Removing failed servers asks in a small popover that lists them by name, instead of a banner that pushed the list down, and says "1 failed server" correctly.
- A redesigned Add servers window: a Paste from clipboard button with the supported formats, links kept one per line, a button that says how many servers it adds, and tidier sources.

## [0.2.2] - 2026-12-01

### Fixed

- Ctrl 1 to Ctrl 6 stopped switching pages in 0.2.1.
- When the window loses its link to the engine, the sidebar says it is reconnecting instead of still showing "Protected".
- The Connect button uses the server highlighted in the list, even when a filter or group hides your earlier pick.
- Remove failed servers from the command palette or the right-click menu asks first, like the button, and says when it covers every group.
- Rule numbers and the move arrows ignore the preset rules hidden from the list.
- The count of new lines in Logs keeps working after 2,000 lines.
- Dates and times follow the app's language.
- Server addresses in non-Latin scripts are converted so Xray can resolve them.
- Switching servers in Whole PC mode no longer turns the Windows proxy off when the old ports take a moment to free up.
- On a PC with several accounts, other accounts can no longer read TunRay's engine connection or VPN-mode activity log, and the app only talks to an engine running as you.
- Later in the update dialog waits a day even if TunRay restarts.
- SHA256SUMS.txt uses Unix line endings, so sha256sum -c works.

## [0.2.1] - 2026-12-01

### Added

- Updates from inside the app. Every 6 hours TunRay checks GitHub for a new version and asks before installing it; the download must carry TunRay's signature, and the app opens again on the new version. Later, Skip this version, Check now and a switch to turn checks off are in the dialog and in Settings › About. If GitHub is blocked and you are connected, the check goes through your server.

### Fixed

- Settings › About showed version 0.1.0; it now shows the version you have.
- A line that was only a protocol name, such as "ss" or "vmess", crashed the engine when pasted or found in a subscription. It is now skipped.
- Hysteria2 servers work in VPN mode; before, the service refused them even though tests passed.
- Changing any setting while VPN mode was on could quietly turn VPN mode off.
- A custom test address without a host could blank the Settings page; the engine now rejects it.
- Pressing Disconnect while a connect was still starting could be undone by that connect, and in VPN mode a cancelled connect could stop the next one.
- If the VPN-mode service stops, the window no longer keeps showing "Protected".
- Activity and Logs no longer stop updating after a burst of connections.
- In VPN mode, removing failed servers or updating a subscription could remove the server you were connected to.
- Importing the same subscription twice at once could delete it.
- IPv6 ranges in rules now apply, WireGuard servers with IPv6 addresses connect, and Shadowsocks servers that need a plugin are marked as unsupported instead of failing.
- Keyboard shortcuts work on Persian and Russian keyboard layouts, and no longer act behind an open dialog.
- A quick double click on Test no longer shows an error and clears the progress.
- Removing the server you are connected to asks first instead of disconnecting silently; bulk remove keeps it.
- The command palette can be searched in Persian, Chinese and Russian.
- Server names can be up to 120 characters in any script; Persian names were cut at about 60.
- An update that is cancelled halfway no longer removes the VPN-mode service.

## [0.2.0] - 2026-12-01

### Added

- When a connection fails, TunRay checks the network directly and says whether your internet is down, your network only lets some sites through, or the server is blocked or offline, in all four languages.
- Subscriptions show the provider's title, traffic used, expiry date and support link when the provider sends them, follow the provider's update interval, and warn 3 days before expiry and at 90% of the traffic.
- Import servers from QR codes in a screenshot or photo: open the image, drop it in, or paste it with Ctrl V. Several codes in one image all come in.
- Remove every server whose last test failed in one click, from the server list, the right-click menu, the command palette or the message after a test, or turn on removing them after each test in Settings › Testing.
- The server list ranks itself fastest first while a test runs.
- A rebuilt Add servers window: pick links or a subscription, a QR code, another app on this PC, or your phone, with a live description of what you pasted. Ctrl V works anywhere in it.
- After an import TunRay shows the new servers and tests them; Settings › Testing can turn the test off.
- Importing from v2rayN, NekoRay or Throne also brings over their subscriptions, so Update keeps those servers current.
- New installs start in VPN mode.
- Hysteria2 servers now work, including salamander obfuscation and passwords with a raw "/" in the link.
- Links that pin the server certificate (pcs, vcn) or use Encrypted Client Hello (ech) pass those settings to Xray.
- Flag emoji in server names show as flags; Windows has no flag emoji, so TunRay brings a small font for just those.
- Ctrl T tests the selected servers.
- A Windows notification says when TunRay connects, switches or disconnects while its window is out of sight, and the tray icon turns from grey to colour when protected, with the server in its tooltip and a Disconnect item in its menu.
- With another VPN connected, tests reach servers through your real network adapter, so results match your own connection, and connecting takes the same path. A server that only answers through the other VPN is retried that way and tagged "via VPN".
- Select several servers with Ctrl A, Ctrl-click or Shift-click, then test or remove them together.
- Automatic subscription updates can run on a custom number of hours.
- The Iranian sites preset also covers large Iranian sites outside .ir, such as Digikala and Aparat.

### Fixed

- Xray no longer starts with a hidden console window.
- A server that doesn't answer now fails in about 7 seconds instead of 10 or more.
- Updated SQLite in the v2rayN and NekoRay importers for RUSTSEC-2026-0459.
- The window uses far less CPU while connected, and screen readers no longer read out the connection timer every second.
- A server whose settings Xray refuses (for example VLESS or Trojan without TLS) no longer stops the whole test; it fails with Xray's reason and the rest are tested.
- VPN mode now asks DNS over HTTPS by name first, so it works through servers that refuse connections to bare IP addresses.
- The other-VPN warning only appears while another VPN is connected, names it, and goes away by itself a few seconds after you disconnect it, without restarting TunRay.
- The window opens at a size that fits the screen above the taskbar, so nothing is cut off on smaller or scaled screens.
- The right-click menu shows the server's signal bars instead of empty ones.
- Delay is now measured like v2rayN measures it, over an open connection. Before, it also counted opening the tunnel, which showed the same server about 3.4 times slower.
- Update no longer says there are no subscriptions when your servers came from links, a QR code or another app; it tests them instead.
- VPN mode checks the tunnel against your own test address instead of always Google's.
- The installer closes TunRay and its engine before updating or uninstalling, so files are no longer locked, and refreshes the desktop icon.
- The app icon is redrawn without a baked-in shadow, so its edges stay clean at desktop sizes.
- The search field shows how many servers match.
- Servers whose links ask for insecure TLS no longer fail outright: Xray 26 refuses that setting, so it is left out and the server is checked normally.
- Switching servers while a test runs is no longer slowed down: the test holds new probes until the switch is done.
- Disconnecting while a connect is still running stays disconnected; before, the connect could turn it back on.
- Tests also go around TunRay's own VPN mode, not only other VPNs, so results always reflect a plain connection.
- Server names lose hidden direction-control characters that reversed or hid text, and mixed Persian and English names display in the right order.
- Closing the window hides it at once.
- Controls follow Material 3: switches, segmented buttons, filled fields, a search bar and snackbars, without glows.
- Far fewer toasts: results the window already shows (finished tests, saved settings, removed servers, a successful import) no longer pop one up. The rest are short, compact and at most two at a time.
- Connecting shows on the server straight away, and picking another server while one is connecting queues it instead of showing an error.
- Connecting is faster: Xray starts without a separate config check, which now only runs to explain a failed start.
- Subscriptions download over every route at once and keep the first answer, and several update in parallel.
- Rule changes now apply straight away in VPN mode too.
- Saving a diagnostics report opens its folder; Show in folder works for paths with spaces.
- The engine stops by itself when the app is gone and nothing is connected, instead of staying in the background.
- Redesigned toasts, fields, switches and choice controls, and a clearer way to remove failed servers.
- The icon has a deeper 3D look, the logo in the app no longer has a box around it, and the installer clears the Windows icon cache so the desktop shortcut updates.
- Rule presets show their names in Persian, Chinese and Russian, and the Persian text uses one term for each thing throughout.

## [0.1.0] - 2026-11-25

### Added

- First release of TunRay, an Xray client for Windows 10 and 11.
- Import from share links, base64 lists, subscription addresses, whole Clash
  or sing-box configs, and v2rayN or NekoRay on the same PC.
- Real delay tests through Xray, with live progress and a Stop button.
- Connect, and switch servers on the same local ports; a failed switch keeps
  the current connection.
- App ports, Whole PC and VPN mode, with a Windows service for VPN mode.
- Subscriptions that update on demand or every 6, 12 or 24 hours.
- Automatic recovery after sleep, network changes or missed checks.
- Rules with presets, an Activity page, Logs, a command palette and a
  right-click server menu.
- English, Persian (right to left), Chinese and Russian.
- Settings for local ports, a password on them, sharing with other devices,
  connecting on launch, starting with Windows, proxy exceptions,
  multiplexing and log detail.
- A diagnostics report with addresses, names and IDs removed.

[Unreleased]: https://github.com/Mahan-Imanian/tunray/compare/v0.3.2...HEAD
[0.3.2]: https://github.com/Mahan-Imanian/tunray/compare/v0.3.1...v0.3.2
[0.3.1]: https://github.com/Mahan-Imanian/tunray/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.11...v0.3.0
[0.2.11]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.10...v0.2.11
[0.2.10]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.9...v0.2.10
[0.2.9]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.8...v0.2.9
[0.2.8]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.7...v0.2.8
[0.2.7]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.6...v0.2.7
[0.2.6]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.5...v0.2.6
[0.2.5]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.4...v0.2.5
[0.2.4]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.3...v0.2.4
[0.2.3]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/Mahan-Imanian/tunray/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/Mahan-Imanian/tunray/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Mahan-Imanian/tunray/releases/tag/v0.1.0
