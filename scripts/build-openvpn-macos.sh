#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Builds the pinned OpenVPN for macOS, for both kinds of Mac, from its released source. OpenSSL, LZO and LZ4 go into the
# program itself, so it needs nothing but macOS. The source archives are kept next to it: OpenVPN and LZO are GPLv2.
# Usage: scripts/build-openvpn-macos.sh [folder, core/cores by default]. Needs a Mac with Xcode's command line tools.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
dest=${1:-$root/core/cores}
version=$(grep -A1 '^#\[cfg(target_os = "macos")\]' "$root/core/crates/vpn-core/src/openvpn.rs" | sed -nE 's/^pub const VERSION: &str = "([0-9.]+)".*/\1/p')
[ -n "$version" ] || { echo "openvpn.rs names no OpenVPN for macOS" >&2; exit 1; }
work=${OPENVPN_BUILD_DIR:-$root/core/target/openvpn-macos}
export MACOSX_DEPLOYMENT_TARGET=13.3
jobs=$(sysctl -n hw.ncpu)
mkdir -p "$work/src"
# Every archive in there is built from and goes out with the release, so none of another version may stay.
find "$work/src" -name 'openvpn-*.tar.gz' ! -name "openvpn-$version.tar.gz" -delete

get() { # url sha256
  local file=$work/src/${1##*/}
  [ -f "$file" ] || curl -fsSL --retry 3 -o "$file" "$1"
  echo "$2  $file" | shasum -a 256 -c - >/dev/null || { rm -f "$file"; echo "$file does not match its pinned hash" >&2; exit 1; }
}
get "https://build.openvpn.net/downloads/releases/openvpn-$version.tar.gz" 159bd402bac1dfba4aafb021bf788be6a18b2238d1214d60fdc6713a72cf1f32
get https://github.com/openssl/openssl/releases/download/openssl-3.6.5/openssl-3.6.5.tar.gz a2157c2830efdec3788939b00c9b0638306d3f0bbb76dc4832ee503bb397df98
get https://www.oberhumer.com/opensource/lzo/download/lzo-2.10.tar.gz c0f892943208266f9b6543b3ae308fab6284c5c90e627931446fb49b4221a072
get https://github.com/lz4/lz4/releases/download/v1.10.0/lz4-1.10.0.tar.gz 537512904744b35e232912055ccf8ec66d768639ff3abe5788d90d792ec5f48b

for arch in arm64 x86_64; do
  dir=$work/$arch
  out=$dir/out
  rm -rf "$dir"
  mkdir -p "$out"
  for a in "$work"/src/*.tar.gz; do tar xzf "$a" -C "$dir"; done
  flags="-arch $arch -O2"
  host=$([ $arch = arm64 ] && echo aarch64 || echo x86_64)-apple-darwin

  (cd "$dir"/openssl-* && ./Configure "darwin64-$arch-cc" no-shared no-tests no-docs no-apps no-module --prefix="$out" --openssldir=/var/empty >/dev/null && make -s -j"$jobs" build_libs && make -s install_dev >/dev/null)
  (cd "$dir"/lzo-* && CFLAGS=$flags ./configure --host="$host" --prefix="$out" --disable-shared --enable-static >/dev/null && make -s -j"$jobs" && make -s install >/dev/null)
  (cd "$dir"/lz4-* && make -s -C lib -j"$jobs" liblz4.a CFLAGS="$flags" && cp lib/liblz4.a "$out/lib/" && cp lib/lz4*.h "$out/include/")
  (cd "$dir/openvpn-$version" &&
    CFLAGS="$flags -I$out/include" LDFLAGS="-arch $arch -L$out/lib" \
      OPENSSL_CFLAGS="-I$out/include" OPENSSL_LIBS="-L$out/lib -lssl -lcrypto" \
      LZO_CFLAGS="-I$out/include" LZO_LIBS="-L$out/lib -llzo2" LZ4_CFLAGS="-I$out/include" LZ4_LIBS="-L$out/lib -llz4" \
      ./configure --host="$host" --disable-plugins --disable-pkcs11 --disable-debug >/dev/null &&
    make -s -j"$jobs")
done

to=$dest/openvpn-$version
mkdir -p "$to"
lipo -create -output "$to/openvpn" "$work"/{arm64,x86_64}/openvpn-"$version"/src/openvpn/openvpn
strip "$to/openvpn"
codesign --force --sign - "$to/openvpn"
# Nothing from Homebrew or this build may be needed at run time.
if otool -L "$to/openvpn" | tail -n +2 | grep -vE '^\s+(/usr/lib/|/System/)|:$'; then
  echo "openvpn needs a library macOS doesn't have" >&2
  exit 1
fi
cp "$work/arm64/openvpn-$version/COPYING" "$to/LICENSE.txt"
"$to/openvpn" --version | head -1 || true
echo "OpenVPN $version for macOS is in $to."
