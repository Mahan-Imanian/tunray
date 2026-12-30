# TunRay for macOS

The Mac app is the same window, engine and pinned Xray version as TunRay for
Windows, in one app for Apple silicon and Intel. It needs macOS 13.3 or
later. It's a beta. Get the `.dmg` from
[Releases](https://github.com/Mahan-Imanian/tunray/releases/latest).

> [!IMPORTANT]
> The Mac app has only been run on GitHub's test machines, with macOS 15 on Apple
> silicon and on Intel. All three modes, the kill switch, WARP and an OpenVPN test
> server worked on both. Nobody has used it day to day yet, and sleep, Wi-Fi
> changes and other macOS versions are untested.

## Opening it the first time

The app isn't signed with an Apple Developer ID, so macOS stops it the first
time. Open **System Settings › Privacy & Security** and choose **Open Anyway**.

## Modes

- **VPN** covers every app. The first time, macOS asks for an administrator's
  password so TunRay can set up its service.
- **Whole PC** sets the system proxy of your network connections, and puts your
  old setting back when you disconnect.
- **Apps** leaves it to the apps you point at the local ports.

## Different from Windows

- Updating from inside the app hasn't been tried on a Mac yet. If it fails,
  download the new `.dmg` and replace the app.
- OpenVPN is built from the same pinned source as the Windows one, with OpenSSL,
  LZO and LZ4 built in.
- Decoys need TunRay's service, which is set up the first time you turn VPN mode
  on. After that they work in every mode. They connected in App ports and VPN
  mode on GitHub's Macs, but haven't been tried against a filter there.
- The kill switch uses macOS's own firewall, pf. **Test a server outside VPN
  mode** opens one server's addresses in it for 10 minutes. It hasn't been
  tried on a Mac yet.

## Where things are

- Your servers and settings: `~/Library/Application Support/app.tunray.desktop/`
- The service: `/Library/Application Support/TunRay/`

To remove the service, run
`sudo "/Library/Application Support/TunRay/tunray-svc" uninstall`, then delete
the app.

## Building

On a Mac with Xcode's command line tools, Node 24 and Rust with both Mac targets:

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
scripts/build-openvpn-macos.sh
cd ui
npm ci
npx tauri build --target universal-apple-darwin --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The disk image is in
`ui/src-tauri/target/universal-apple-darwin/release/bundle/dmg/`.
