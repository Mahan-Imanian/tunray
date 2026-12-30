# TunRay for Linux

The Linux app is the same window, engine and pinned Xray build as TunRay for
Windows. It's a beta. Get it from
[Releases](https://github.com/Mahan-Imanian/tunray/releases/latest).

It has been run on virtual machines with Ubuntu 22.04, Ubuntu 26.04 and Fedora 44
with KDE Plasma. On arm64 it was installed and opened, but VPN mode hasn't been
run there. Sleep on a real PC is untested.

## What you need

- A 64-bit PC, x86_64 or arm64.
- For the packages: a distribution with systemd, WebKitGTK 4.1 and glibc 2.35
  or later. Ubuntu 22.04 is the oldest Ubuntu that has them.
- For VPN mode: nftables, which the packages bring in.
- For OpenVPN servers: your distribution's own `openvpn`, also brought in by
  the packages.

## Which file to take

| File | What works |
|---|---|
| `.deb` for Debian and Ubuntu | Everything |
| `.rpm` for Fedora and openSUSE | Everything |
| `.AppImage` | App ports and Whole PC. VPN mode and OpenVPN need the service, which only the packages can install. |

```bash
sudo apt install ./TunRay_<version>_amd64.deb
```

## Modes

- **VPN** covers every app through a virtual adapter. A small service does the
  part that needs root. systemd starts it when TunRay asks and it ends when it
  has nothing left to do.
- **Whole PC** sets the desktop's proxy. It works on GNOME, on desktops that use
  GNOME's settings, and on KDE Plasma. On others TunRay says it can't set it, and
  you can use VPN mode or App ports.
- **Apps** leaves it to the apps you point at the local ports.

## Kill switch

While it blocks, only TunRay's own programs and your local network can use the
internet. It's a table of its own in nftables, `tunray_kill`, so your other
firewall rules stay as they are.

- It also blocks what this PC forwards for others, such as containers, virtual
  machines and a shared hotspot.
- The block ends if the service itself is killed, as on Windows, so a crash can't
  leave the PC without internet for good.
- **Settings › Connection › Test a server outside VPN mode** opens one server's
  addresses for 10 minutes and nothing else, as on Windows.

## Different from Windows

- In-app updates of the deb and rpm packages ask for your password. The AppImage
  replaces its own file, which keeps its old name, so the name can show an older
  version than the one inside. The deb and the AppImage were updated this way on
  Ubuntu 22.04. The rpm hasn't been tried. If an update fails, install the new
  package over the old one.
- On Wayland, the desktop may not pass global shortcuts to TunRay while another
  window is in front.
- GNOME shows tray icons only with an extension such as AppIndicator. Ubuntu has
  it switched on.
- A service managed by something other than systemd isn't supported, so there is
  no VPN mode on such distributions.

## Where things are

- Your servers and settings: `~/.local/share/app.tunray.desktop/`
- Programs: `/usr/libexec/tunray/`
- The service's log: `journalctl -u tunray-svc`

Removing the package also removes the service and its firewall rules. Your servers
stay.

## Building

You need Rust, Node 24 and these packages on Ubuntu 22.04 or later:

```bash
sudo apt install build-essential libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev librsvg2-dev patchelf rpm file xdg-utils
cd ui
npm ci
npx tauri build --config '{"bundle":{"createUpdaterArtifacts":false}}'
```

The build downloads Xray and checks it against its pinned hash. The packages are
in `ui/src-tauri/target/release/bundle/`.
