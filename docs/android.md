# TunRay for Android

The Android app runs the same Rust engine as TunRay for Windows, and the same
pinned Xray build. The screens are made for phones and tablets.

## What you need

- Android 7.0 or later.
- Servers of your own, a subscription, or Cloudflare WARP. TunRay comes with no
  servers.

One APK works on every phone: it holds arm64-v8a, armeabi-v7a, x86_64 and x86.
Android asks you to allow installs from the app you open the APK with.

## First steps

1. Open TunRay and press **Add servers**. Paste a subscription or links, scan a
   QR code, or open a picture or a file. Links shared to TunRay from another app
   work too, and TunRay asks before it adds them.
2. Pick a server or a whole group under **Servers**. A group connects to its
   fastest server.
3. Press **Connect**. The first time, Android asks whether TunRay may set up a
   VPN.

Without servers, the first screen can look for a way to Cloudflare WARP on your
network.

## Staying connected

- When your server stops answering, TunRay tests its whole group at once and
  moves to the fastest that answers. Another group takes over only when nothing
  in yours does, and TunRay goes back once your group works again.
- The VPN stays open while it moves, so apps don't fall back to your plain
  connection in between.
- When the phone loses its internet or changes networks, TunRay waits for the
  new one and checks the connection.
- **Keep WARP working on every network** remembers which WARP addresses and
  ports got through on each network and looks for new ones when they stop.

Some phones close apps in the background to save power. If that happens, open
**Settings › Battery** and let TunRay run without limits.

## Rules

- **Apps:** every app uses the VPN, only the apps you pick, or all except those.
  **Tick the Iranian apps on this phone** marks the installed banking, payment and government apps
  TunRay knows, so they can see your real connection.
- **Sites:** presets for Iranian, Chinese and Russian sites, a short ad block
  list, and your own rules: direct, through the server, or blocked.

## If the connection ends

By default traffic goes out directly again after you disconnect, or after a
connection that couldn't come back.

- **Block traffic if the connection ends** keeps the VPN open without a server,
  so apps get no internet until you connect again or disconnect.
- Android's own **Always-on VPN** with **Block connections without VPN** is
  stronger, because Android enforces it even when TunRay isn't running. The row
  in Settings opens that page. While it's on and TunRay is disconnected, apps have no
  internet, even though TunRay says they use it directly: Android doesn't tell
  apps about this setting.

## Quick settings, restarts and notifications

- Add the TunRay tile to Quick Settings to connect and disconnect from there.
- **Connect when the phone starts** uses the server or group you picked last.
- While connected, a notification shows the server and has a **Disconnect**
  button.

## Your data

Servers, rules and settings stay in the app's private storage. TunRay turns off
Android's cloud backup for them, because they hold your server passwords.
**Save a backup** asks where to put one file that you can restore on another
phone or in TunRay for Windows, and back. That file holds the passwords in plain
text.

The app has no account, analytics or ads. It makes the same network requests as
the Windows engine, listed in [How TunRay works](how-it-works.md#network-requests),
except for the update check, which the Android app doesn't have.

## Different from Windows

- The VPN covers the phone. There is no Whole PC or App ports mode.
- No OpenVPN servers. Links, subscriptions and configs for every other protocol
  in the README work.
- No automatic updates.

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
r28c, Go 1.27 and Rust with the four Android targets.

```bash
scripts/build-xray-android.sh        # Xray for the four CPU types, from pinned source
scripts/build-engine-android.sh      # the Rust engine for the same four
scripts/stage-android.sh             # puts both into the project and checks them
cd android
./gradlew testDebugUnitTest lintDebug
./gradlew assembleRelease
```

The APK is in `android/app/build/outputs/apk/release/`. Without
`android/key.properties` it's signed with the local debug key, which is fine for
testing. An app signed with another key can't update it.
