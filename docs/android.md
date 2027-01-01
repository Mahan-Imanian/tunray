# TunRay for Android

The Android app runs the same Rust engine as TunRay for Windows, and the same
pinned Xray build. The screens are made for phones and tablets. This is a beta: it
has been tested on virtual devices with Android 9 and 13, with no full check on a
real phone yet.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/android-home-dark.png">
    <img src="assets/android-home-light.png" alt="Home in TunRay for Android with sample data: a map with Germany in colour, connected to Frankfurt with 48 ms." width="300">
  </picture>
  &nbsp;&nbsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/android-servers-dark.png">
    <img src="assets/android-servers-light.png" alt="The Servers page in TunRay for Android with sample data: seven servers sorted by delay, from 48 ms up." width="300">
  </picture>
</p>

## What you need

- Android 7.0 or later.
- Servers of your own, a subscription, or Cloudflare WARP. TunRay comes with no
  servers.

`TunRay_<version>_android-universal.apk` works on every phone. There is also a
smaller APK for each processor type:

| File ends in | For |
|---|---|
| `_android-arm64.apk` | 64-bit ARM (arm64-v8a), which most phones have |
| `_android-armv7.apk` | 32-bit ARM (armeabi-v7a), on older phones |
| `_android-x86_64.apk`, `_android-x86.apk` | Intel and AMD processors |

If you aren't sure, take the universal one. Android refuses an APK made for
another processor. Android also asks you to allow installs from the app you open
the APK with. When TunRay updates itself it always gets the universal APK.

## First steps

1. Copy a subscription address or links from your provider, open TunRay and
   press **Paste from the clipboard**. **Other ways to add servers** scans a QR
   code or opens pictures and files, several at once. Links, files and pictures
   of codes shared to TunRay from another app work too, and TunRay asks before
   it adds them.
2. Press **Connect** to use the server or group you picked last, or the fastest
   server if you picked none. **Servers** has the whole list.
3. The first time, Android asks whether TunRay may set up a VPN. The map on Home
   turns from grey to teal once you're connected.

## Home

- The map shows the countries of your servers with the delay of the fastest one
  in each. Tap a flag to connect there. The country comes from the flag, the
  country, the city or the country code in a server's name, and while you're
  connected from the place your traffic leaves the internet. When a name gives no
  country, TunRay looks the server's IPv4 address up in a table inside the app, and
  a test reads the country through the server.
- The map also shows the state of the connection:
  - Testing before a connection: a line goes out to every country with servers. It turns solid when a
    server there answers, and the fastest one so far is filled. Below the map
    signal bars reach up until the test is over, next to the fastest server so
    far.
  - Connecting: a light goes along the way to the server.
  - Connected: the way closes, and the map slowly turns teal.
  - Reconnecting: the way breaks near the server and turns amber.
  - Disconnected: the teal fades out, and there is no way to the server.
  - Failed or blocked: the way is red, with a cross in it.
- The way starts in the country your phone is in. TunRay takes that from the
  mobile network or the SIM, needs no permission for it and never sends it. A
  phone with neither shows the pins and the colours, without the lines.
- Nothing on the map moves while you stay connected or disconnected. With
  **Reduce motion** on, the pictures of the other states stand still too.
- The country in use has a large pin whose ring shows the state. The others have a
  small one with the flag and the delay, and a tap connects to the fastest server
  there. Where there's no room for the delay, only the flag shows.
- The map shows the country sites see a server in, once a test has read it. Until
  then it goes by the server's name or address. A WARP server shows the country
  read through another WARP server, or else the one your phone is in.
- While TunRay connects, a card shows your phone, the server and the internet. A
  light runs along the links between them, they fill up when traffic gets
  through, and the first one breaks when the connection is lost.
- **Connect** has a row of its own and stays in the same place in every state. A
  second tap within half a second does nothing, so a double tap can't cancel.
- Under the map are the server, the time connected, the address other sites see,
  and the download and upload speed of the last seconds. Tap a speed for the
  checks of this connection, the data it used and the sites used most. When a
  connection took less than three seconds, TunRay says how long.
- **Test all**, **Speed test**, **Update** and **Apps** are one tap each. **Test
  all** opens **Servers**, the only page that shows how far your test is. While
  you use a WARP server, **New IP** takes the place of **Update**.
- **Quick switch** has your fastest servers, with **Fastest** first unless
  **Connect** already goes there. Each one is the flag of its country with the
  delay under it, and every country comes once, with its fastest server. Phones with a low screen show only the row
  of flags, or leave it out. Where it is left out, **Fastest** takes the place of
  **Apps**, which is also under **Rules**.
- The pill at the top shows what is left of your plan when your provider says.
- If no server answers, the four buttons become ways out: update your
  subscriptions and connect again, choose another server, look for a WARP
  connection, or pick apps. Tap the message to read all of it.
- Short messages unfold from the logo here and fold back into it, and rise out of the menu on the other
  pages. A tap or a swipe sends one away, and the color behind **Undo** shows how
  long you can still take a change back.
- On a wide tablet the server list stays beside the map.

For Cloudflare WARP, open **Add servers** and pick **Free WARP from
Cloudflare**. The first screen offers the same when you have no servers yet.
Choose **Scan** or **By hand**.
While it looks, a ring shows how far it is and about how long is left, learned
from the searches on your phone. Each quarter of the ring is a step: getting
keys, searching, checking the best and testing data. WireGuard, HTTP/2 and
HTTP/3 are tried at once, and the ring swells where an address answered. Below
it stand the best pings, with the fastest protocol in colour.
You can close the panel: the search goes
on, Home shows it, and a message tells you how it ended. When a WARP server
doesn't connect and TunRay looks for another way in by itself, Home shows that
too. **By hand** adds a WARP server with the
transport, address and port you choose, without looking.

WARP needs keys from Cloudflare first. If your network blocks that request, TunRay
sends it through one of your servers that passed a test in the last day, so
Cloudflare sees that server's address. With no such server, connect to another
network once, such as a phone hotspot. TunRay keeps the keys once it has found a
WARP server that works. A search that finds none asks for new keys next time.

**WARP country**, in **Settings › Connection** and in a WARP server's panel,
lists the countries you have a server in. Pick one and TunRay reaches WARP
through your server there, so WARP should show that country. **Same as mine**
goes back to WARP on its own.

## Testing and managing servers

- **Test all** tries each server's port before the full test, so servers that are
  gone don't hold up the rest. **Fastest** asks the servers that did well last
  time first. If you connect while a test runs, it uses what the test has found so
  far and lets it go on. Results from another network don't choose the server.
- If the phone loses its network during a test, servers that didn't answer keep
  their last result, and TunRay says how many it left out. This was checked on a
  virtual device, with the VPN on and off, but not yet with airplane mode or a
  lost mobile signal. When the network stays on without internet, servers that
  work can still show as failed.
- **Remove failed servers after a test** tests the servers that failed once more
  and removes only those that fail both times. If the servers that passed have
  stopped answering too, it removes nothing, and Logs says why.
- **Sort** by delay, speed, name or the provider's own order. Names sort by their
  numbers, so 9 comes before 10. **Highest number in the name first** puts the
  newest servers on top when a provider counts them up.
- **Speed test:** once connected, the button on Home tests the connection in use.
  Otherwise it tests your fastest servers. A speedometer follows the speed, on a
  scale up to 1000 Mbps.
- A server that doesn't answer gets a second try on its own, while the other
  servers go on. A TLS server is tried several ways at once then: as it is, with
  its first message split, with F&F, and with a decoy. The way that works is kept
  for that server on that network and used when it connects, and the server shows
  **split**, **F&F** or **decoy** under its name.
- A **decoy** helps where the network blocks a server by its name. The network
  first sees the name of a site it allows, in a message made to end before the
  server, and the real connection follows. It needs no root.
  [How TunRay works](how-it-works.md) explains it under "Censored networks".
- While a test runs, the bars of every server that waits keep reaching up. A
  server that answers takes its place in the list at once, the fastest first.
  Nothing moves while your finger is on the list.
- The bar at the top of **Servers** shows the server in use and connects or
  disconnects.
- The arrow at the end of a server opens **Test ping** and its menu below it.
  The result shows in its row, which moves to its new place a moment later.
- **Test all** tests the delay of every server, and **Speed** the download
  speed of the ones that answered. Before it tests the speed of several servers
  it says how much data that can use.
- The search field looks in names, groups and protocols, and the arrows in it
  sort by delay, speed or name, or keep the provider's order.
- The row under it shows all, working or untested servers, the ones that gave no
  answer, or one group. **No answer** can also remove those servers. While one
  group is shown, **Fastest** and the tests are for that group.
- Tap a server to connect to it. While connected, TunRay moves to it. Only the
  arrow opens a server without connecting. A tap on the one in use opens it too,
  and never disconnects. On a wide tablet a tap shows a server's details, with
  **Connect** below them.
- Long-press a server to select several, or choose **Select all** in a group's
  menu. You can then test their delay or
  speed, copy their links, or remove them together.
- A server's menu shows its last delay and speed, and lets you copy its link,
  show it as a QR code for another phone, share it, edit it, or trust its
  certificate when its link turns certificate checks off. **Check services** opens
  Telegram, YouTube, Instagram and ChatGPT through the server and says which work.
  A server behind Cloudflare can move to a Cloudflare address that works better on
  your network. WARP servers can
  get a new IP address, look again for a way in on this network, or have their
  transport, address, port and site name changed by hand. **Show an allowed site
  first (decoy)** is there too, for HTTP/2.
- A server that isn't from a subscription can have an **Entry server**, such as
  WARP, that its connections go through first. By default TunRay tries the server
  directly and uses the entry only when that fails, and remembers it for that
  network. **Always** never connects directly. If the entry is removed then, the
  server doesn't connect until you pick another one or **None**.
- A subscription shows what is left of its data and days, with a button that
  updates it. Its menu changes its address, User-Agent, name filter, device id and
  entry server (another server its connections go through first), copies its address,
  opens the provider's support or website links when it has them, and can remove
  it while keeping its servers.
- **Settings › Advanced** sets the background retest interval, how many servers
  are tested at once and how long they get, how much a speed test downloads, how
  long it may take and from where, the test address, whether a test also checks
  that data flows (about 100 KB per working server), how **Get past site
  filters** splits a message, multiplexing, and how much the engine logs.
- **Settings › Get past site filters** splits the first TLS message for every
  server that supports it, which can help where a network filters by site name.
  You rarely need it: when a server doesn't answer, a connect tries the split, F&F
  and the decoy on it by itself, and Home says so while it does. Cancel ends it. If
  you turned **Find a split that works on its own** off and the network filters, the
  main button on Home becomes **Get past the filter**, which turns it on and connects.
- **Default TLS fingerprint**, also there, sets which browser your TLS servers see,
  for links that name none.
- **Settings › Your subscriptions** lists them with what is left of each, and
  adds, updates and changes them.
- **Settings › Local ports** opens a SOCKS5 and an HTTP port for other apps, with
  a password unless you turn that off, and can share them with devices on the
  same Wi-Fi or hotspot. It's off at first.
- **Settings › Support TunRay**, at the end of the page, opens the developer's Buy Me
  a Coffee page in the browser.
- **Settings › Privacy** says what TunRay sends, to whom and when.
- On a tablet, a server's details stay open next to the list.
- **Settings › Activity** lists the sites your apps reached, and can show only
  those that went one way. Tap one to send it direct, through the server, or
  block it.
- **Settings › Connection health** shows the last check, the average delay, the
  missed checks and the data used by this connection.

## Staying connected

- When your server stops answering, TunRay tests its whole group at once and
  moves to the fastest that answers. Another group takes over only when nothing
  in yours does, and TunRay goes back once your group works again.
- The VPN stays open while it moves, so apps don't fall back to your plain
  connection in between.
- **Settings › Automatic switching** decides which countries and groups TunRay may
  move to by itself, and which servers **Fastest** may choose. It never picks your own country unless you allow it, which
  leaves out WARP too, since WARP keeps your country. A server you pick yourself
  always connects.
- When the phone loses its internet or changes networks, TunRay waits for the
  new one and checks the connection.
- **Keep WARP working on every network** remembers which WARP addresses and
  ports got through on each network and looks for new ones when they stop.

Some phones close apps in the background to save power. If that happens, open
**Settings › Battery** and let TunRay run without limits.

On Android 9 with a network cable, Android can turn Ethernet off when a VPN
starts and leave it off. TunRay then says it is waiting for the internet.
Unplug the cable and plug it in again; it can take two tries.

## Rules

- **Apps:** every app uses the VPN, only the apps you pick, or all except those.
  **Tick the Iranian apps on this device** marks the installed banking, payment and government apps
  TunRay knows, so they can see your real connection.
- **Sites:** presets for Iranian, Chinese and Russian sites, a short ad block
  list, and your own rules: direct, through the server, or blocked. Each rule has its own
  switch. Your own rules can move up and down, since the first match wins, and
  **Where would a site go?** shows which rule a site meets.

## If the connection ends

When a connection that worked ends by itself, TunRay tries three more times, and
starts counting again when the phone changes networks or once a connection has
lasted 2 minutes. Each try tests the server's group first and then the other
groups, as far as **Automatic switching** allows. With that off, only the same
server is tried. If the internet works and still no server connects, TunRay stays
disconnected and says so, and traffic goes out directly again.

**When nothing on the internet answers,** TunRay closes the VPN and keeps looking
for up to 15 minutes, also in the background, and connects once something opens or
the phone joins another network. **Your traffic isn't protected during that time,**
and the notification says so. If TunRay reconnects while you're away, a notification
pops up. After 15 minutes it stops, with a **Connect** button in the notification.
Android can delay these looks while the screen is off.

A connected server that stops answering is given 15 minutes too, and apps wait for
it. After that TunRay disconnects.

TunRay doesn't reconnect when another VPN app takes over. If another VPN is on when
the phone starts or TunRay opens, TunRay leaves it on. Pressing **Connect** or the
tile ends the other VPN, because Android runs one at a time.

- **Block traffic if the connection ends** keeps the VPN open without a server.
  TunRay goes on trying, and apps get no internet until it's back or you
  disconnect. If another VPN app takes over, the block ends and a notification
  says so.
- Android's own **Always-on VPN** with **Block connections without VPN** also
  works when TunRay isn't running. In our test on Android 9 it let no connection
  out, but name lookups still went out while TunRay was disconnected. Newer
  Android versions weren't tested for this. The row
  in Settings opens that page, and from Android 10 it shows whether the setting
  is on while TunRay is running. While it's on and TunRay is disconnected, apps
  have no internet.

## Quick settings, restarts and notifications

- Add the TunRay tile to Quick Settings to connect and disconnect from there.
  From Android 13, **Settings › Add the Quick Settings tile** does it for you.
  On a locked phone, disconnecting asks for the unlock first (for the
  notification's button, from Android 12).
  It changes as soon as you tap it and follows the connection while the panel
  is open.
- **When the app opens** can connect to the last server or the fastest one by
  itself, once Android has allowed the VPN.
- **Connect when the device starts** uses the server or group you picked last.
- While connected, a notification in TunRay's colour shows the server, where
  your traffic leaves the internet and how long you've been connected. It has
  **Disconnect** and **Servers** buttons, and **Connect again** when traffic is
  blocked.

## Your data

Servers, rules and settings stay in the app's private storage. TunRay turns off
Android's cloud backup for them, because they hold your server passwords.
**Save a backup** asks where to put one file that you can restore on another
phone or in TunRay for Windows, and back, with or without the settings. That file holds the passwords in plain
text.

The app has no account, analytics or ads. It makes the same network requests as
the Windows engine, listed in [How TunRay works](how-it-works.md#network-requests),
with its own update check, described below.

## Updates

TunRay looks for a new version on GitHub a few seconds after it starts, when you
open it more than an hour after the last check, every 6 hours while it runs, and
about once a day on Wi-Fi when it isn't open. It reads `SHA256SUMS.txt` from the
newest release, which names the Android app and its checksum. If GitHub can't be
reached directly and you're connected, it goes through your server.

A new version is downloaded on Wi-Fi. On mobile data TunRay only tells you and
how big it is, and **Download** gets it there too. A download that stops goes on
from where it was. TunRay checks the file's checksum and signing key before it
hands it to Android, and Android refuses an app signed with another key.

- From Android 12 on, the new version goes in by itself once TunRay has been off
  the screen for a minute and isn't connected. While you're connected it waits,
  and a notification lets you install it. TunRay reconnects after that.
- Before Android 12, and when Android insists, you confirm the install. The first
  time, Android also asks you to allow TunRay to install apps.

**Settings › About** shows the version, checks at once and turns **Automatic
updates** off.

## Different from Windows

- The VPN covers the phone. There is no Whole PC or App ports mode.
- No OpenVPN servers. Links, subscriptions and configs for every other protocol
  in the README work.
- No rules for single programs. **Apps** decides per app instead.
- No firewall kill switch, tray or keyboard shortcuts.

## How it works

Android's `VpnService` opens the network interface. The app passes it to the
engine, and only the running Xray gets it. Xray is a separate program inside the
APK, started and replaced by the engine, so moving to another server doesn't
close the VPN. TunRay itself is left out of the VPN, and its connections to your
servers go out directly.

The interface carries IPv4 and IPv6, so IPv6 can't go around the VPN. Name
lookups go through the server.

## Building

You need JDK 17, the Android SDK with platform 37.2 and build tools 37.0.0, NDK
r28c, Go 1.27.5 and Rust with the four Android targets. Build on Windows, in Git
Bash: the 32-bit Xray builds are pinned by hash, and the Linux and Mac compilers
leave another tag in them.

```bash
scripts/build-xray-android.sh        # Xray for the four CPU types, from pinned source
scripts/build-engine-android.sh      # the Rust engine for the same four
scripts/stage-android.sh             # puts both into the project and checks them
cd android
./gradlew testDebugUnitTest lintDebug
./gradlew assembleRelease
```

The map and the flags are in the repo. `scripts/android-world.mjs` builds them
again and lists the packages it needs. `scripts/android-places.mjs` does the same
for the table that gives a server its country.

The APKs are in `android/app/build/outputs/apk/release/`: `app-universal-release.apk`
and one for each processor type. All have the same version code. Without
`android/key.properties` they're signed with the local debug key, which is fine for
testing. An app signed with another key can't update it.

For the app to find a release, its files have to include the APK as
`TunRay_<version>_android-universal.apk` and a line for it in `SHA256SUMS.txt`.
Every release needs the same signing key and a higher version. A release without
an APK is passed over.

The release workflow builds and signs the APKs with four repository secrets:
`ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and
`ANDROID_KEY_PASSWORD`. It stops when one is missing.

To try an update without a release, build the app with
`-PtunrayReleases=http://<address>/releases` and serve `latest/download/SHA256SUMS.txt`
and `download/v<version>/<apk>` there.
