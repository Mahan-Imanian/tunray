# Third-party software

TunRay 0.2.5 and later is under the PolyForm Shield License 1.0.0 (see [LICENSE](LICENSE)). Versions up to and
including 0.2.4 were released under GPL-3.0. None of the third-party parts below are covered by TunRay's licence. Each
keeps its own.

## Bundled programs

The Windows installer and portable zip carry these programs, unchanged, as separate programs that TunRay starts. The
sections for the other systems say what their packages carry.

### OpenVPN 2.6.23

- What: `openvpn.exe` with `libcrypto-3-x64.dll`, `libssl-3-x64.dll`, `libpkcs11-helper-1.dll`, `legacy.dll` and
  `vcruntime140.dll`, in `cores/openvpn-2.6.23`. Used only for OpenVPN servers in VPN mode. For 32-bit Windows the first
  two DLLs are `libcrypto-3.dll` and `libssl-3.dll`, for ARM64 `libcrypto-3-arm64.dll` and `libssl-3-arm64.dll`.
- Taken from: the official Windows installers `OpenVPN-2.6.23-I002-amd64.msi`, `OpenVPN-2.6.23-I002-x86.msi` and
  `OpenVPN-2.6.23-I002-arm64.msi`, signed by OpenVPN Inc. `scripts/fetch-cores.ps1` checks the installer and every file
  against pinned SHA-256 hashes.
- Licence: GNU General Public License version 2, with OpenVPN Inc.'s exceptions for linking with OpenSSL and with
  Apache-2.0 libraries. The bundled components (OpenSSL, LZO, pkcs11-helper) have their own terms. The full text
  ships as `cores/openvpn-2.6.23/LICENSE.txt`.
- Source: every TunRay release attaches the exact source, `openvpn-2.6.23.tar.gz`, as published at
  <https://build.openvpn.net/downloads/releases/>. Its signature checks against the OpenVPN security key
  (fingerprint F554 A368 7412 CFFE BDEF E0A3 12F5 F7B4 2F2B 01E7).
- "OpenVPN" is a trademark of OpenVPN Inc. TunRay is not made or endorsed by OpenVPN Inc.

### Xray-core 26.12.31

- What: `xray.exe` in `cores/26.12.31`, the engine for every other server type.
- Licence: Mozilla Public License 2.0. Source: <https://github.com/XTLS/Xray-core>.

### Wintun 0.14.1

- What: `wintun.dll` in `cores/26.12.31`, the virtual network adapter VPN mode uses with Xray and with OpenVPN.
- Licence: the Wintun prebuilt binaries licence, which allows redistributing the unmodified DLL. Source and licence:
  <https://www.wintun.net/>.

### Xray-core 26.12.31 for Android

- What: `libxray.so` in the Android app, a separate program that TunRay starts. The arm64-v8a and x86_64 files are Xray's
  own release builds. Xray publishes none for armeabi-v7a and x86, so TunRay builds those two, unchanged, from the same
  commit (676eaf66f8f05d4d558ee7a74b4736623d3feeb9) with `scripts/build-xray-android.sh`.
- Licence: Mozilla Public License 2.0. Source: <https://github.com/XTLS/Xray-core>.

### Xray-core 26.12.31 for Linux and macOS

- What: `xray` in `cores/26.12.31`, Xray's own release builds for x86_64 and arm64. `scripts/fetch-cores.sh` checks each
  against its pinned SHA-256 hash.
- Licence: Mozilla Public License 2.0. Source: <https://github.com/XTLS/Xray-core>.

The Linux packages don't carry OpenVPN. They use the distribution's own `openvpn` package.

### OpenVPN 2.6.24 for macOS

- What: `openvpn` in `cores/openvpn-2.6.24` of the Mac app, a separate program that TunRay starts for OpenVPN servers.
  `scripts/build-openvpn-macos.sh` builds it, unchanged, from `openvpn-2.6.24.tar.gz` and checks every source file
  against a pinned SHA-256 hash.
- Built into it: OpenSSL 3.6.5 (Apache License 2.0), LZO 2.10 (GNU General Public License version 2 or later) and
  LZ4 1.10.0's library (BSD 2-Clause).
- Licence: GNU General Public License version 2, with OpenVPN Inc.'s exceptions for linking with OpenSSL and with
  Apache-2.0 libraries.
- Source: a release that has the Mac app attaches the exact sources of all four.

## Code and fonts built into the app

### UI components

- `ui/src/components/ui/` and `ui/src/hooks/use-mobile.ts` come from [shadcn/ui](https://github.com/shadcn-ui/ui),
  MIT License, Copyright (c) 2023 shadcn.
- `ui/src/components/ui/globe.tsx` is based on the Globe component from [Magic UI](https://github.com/magicuidesign/magicui),
  MIT License, Copyright (c) Magic UI, and draws with [cobe](https://github.com/shuding/cobe), MIT License,
  Copyright (c) 2021 Shu Ding.

### Site lists

- The Iranian, Chinese and Russian site presets in `core/crates/vpn-core/src/routing/sites.rs` are taken from
  [domain-list-community](https://github.com/v2fly/domain-list-community), MIT License, Copyright (c) 2018-2019 V2Ray.

### Fonts

- Manrope, Vazirmatn and Geist (the text on Linux), bundled through Fontsource, are under the SIL Open Font License 1.1.
  Geist Mono and Roboto Flex (also OFL 1.1) are used only on development comparison screens.

### Libraries

The app and engine are compiled with open-source Rust crates and npm packages. As of 0.2.7 they are under permissive
licences (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0, 0BSD, BlueOak-1.0.0, CDLA-Permissive-2.0, Unlicense or CC0),
with these exceptions:

- MPL-2.0: `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short` and `option-ext` (used by Tauri), and
  `lightningcss` (build time only). They are used unchanged. Their source is on crates.io and npm.
- `r-efi` offers MIT, Apache-2.0 or LGPL-2.1-or-later. TunRay uses it under MIT or Apache-2.0.

The Android app also contains:

- Jetpack Compose, Material 3, CameraX and the other AndroidX libraries, Kotlin, kotlinx.coroutines and
  kotlinx.serialization, all under the Apache License 2.0.
- [ZXing](https://github.com/zxing/zxing) core 3.6.0, for QR codes, under the Apache License 2.0.
- Icons from [Heroicons](https://heroicons.com) 2.2.0, copyright Tailwind Labs, Inc. (MIT), converted to Android
  drawables, and the Manrope and Vazirmatn fonts (SIL Open Font License 1.1).
- A map made from [Natural Earth](https://www.naturalearthdata.com) data (public domain), taken from
  [world-atlas](https://github.com/topojson/world-atlas) 2.0.2, Copyright 2013-2019 Michael Bostock (ISC).
- Country flags from [flag-icons](https://github.com/lipis/flag-icons) 7.10.0, Copyright (c) 2013 Panayiotis Lipiridis
  (MIT), converted to small pictures.
- A table of the country each IPv4 address is in, made from
  [geo-whois-asn-country](https://github.com/sapics/ip-location-db) 2.3.2026061719 (CC0 1.0) and
  [iptoasn.com](https://iptoasn.com) data (public domain).
- The [Buy Me a Coffee](https://buymeacoffee.com) button, unchanged. The name and logo belong to Buy Me a Coffee, and
  TunRay's licence doesn't cover them.

The map in the desktop apps is the same Natural Earth map, from the same world-atlas version.

The country flags in the Windows app are from [flag-icons](https://github.com/lipis/flag-icons) 7.9.0, MIT License, Copyright (c) 2013
Panayiotis Lipiridis.

The button in Settings › About is Buy Me a Coffee's own image, unchanged. The name and logo belong to Buy Me a Coffee.

`core/Cargo.lock`, `ui/src-tauri/Cargo.lock` and `ui/package-lock.json` list every package and version.

## MIT License text

The components listed above under the MIT License, each with its own copyright line, come with these terms:

> Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
> documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
> rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
> persons to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
> Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
> WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
> COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
