# Third-party software

TunRay is GPL-3.0 (see [LICENSE](LICENSE)). The installer and the portable zip also carry these programs, unchanged,
as separate programs that TunRay starts. Each keeps its own licence.

## OpenVPN 2.6.23

- What: `openvpn.exe` with `libcrypto-3-x64.dll`, `libssl-3-x64.dll`, `libpkcs11-helper-1.dll`, `legacy.dll` and
  `vcruntime140.dll`, in `cores/openvpn-2.6.23`. Used only for OpenVPN servers in VPN mode.
- Taken from: the official Windows installer `OpenVPN-2.6.23-I002-amd64.msi`, signed by OpenVPN Inc.
  `scripts/fetch-cores.ps1` checks the installer and every file against pinned SHA-256 hashes.
- Licence: GNU General Public License version 2, with OpenVPN Inc.'s exceptions for linking with OpenSSL and with
  Apache-2.0 libraries. The bundled components (OpenSSL, LZO, pkcs11-helper) have their own terms. The full text
  ships as `cores/openvpn-2.6.23/LICENSE.txt`.
- Source: every TunRay release attaches the exact source, `openvpn-2.6.23.tar.gz`, as published at
  <https://build.openvpn.net/downloads/releases/>. Its signature checks against the OpenVPN security key
  (fingerprint F554 A368 7412 CFFE BDEF E0A3 12F5 F7B4 2F2B 01E7).
- "OpenVPN" is a trademark of OpenVPN Inc. TunRay is not made or endorsed by OpenVPN Inc.

## Xray-core 26.11.9

- What: `xray.exe` in `cores/26.11.9`, the engine for every other server type.
- Licence: Mozilla Public License 2.0. Source: <https://github.com/XTLS/Xray-core>.

## Wintun 0.14.1

- What: `wintun.dll` in `cores/26.11.9`, the virtual network adapter VPN mode uses with Xray and with OpenVPN.
- Licence: the Wintun prebuilt binaries licence, which allows redistributing the unmodified DLL. Source and licence:
  <https://www.wintun.net/>.
