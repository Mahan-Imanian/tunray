#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
# Downloads the pinned Xray for Linux or macOS and checks it against the hash the engine pins.
# Usage: scripts/fetch-cores.sh [linux|macos] [x86_64|aarch64] [folder, core/cores by default]
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
system=${1:-$([ "$(uname -s)" = Darwin ] && echo macos || echo linux)}
arch=${2:-$(uname -m)}
[ "$arch" = arm64 ] && arch=aarch64
dest=${3:-$root/core/cores}

case "$system-$arch" in
  linux-x86_64) zip=Xray-linux-64 file=xray ;;
  linux-aarch64) zip=Xray-linux-arm64-v8a file=xray ;;
  macos-x86_64) zip=Xray-macos-64 file=xray-x86_64 ;;
  macos-aarch64) zip=Xray-macos-arm64-v8a file=xray-arm64 ;;
  *) echo "No Xray build for $system $arch" >&2; exit 1 ;;
esac

read -r version hash < <(grep -A1 "target_os = \"$system\", target_arch = \"$arch\"" "$root/core/crates/vpn-core/src/xray/core.rs" |
  sed -nE 's/.*\("([0-9.]+)", "([0-9a-f]{64})"\).*/\1 \2/p')
[ -n "$hash" ] || { echo "core.rs pins no Xray for $system $arch" >&2; exit 1; }

sha() { (sha256sum "$1" 2>/dev/null || shasum -a 256 "$1") | cut -d' ' -f1; }
if [ -f "$dest/$version/$file" ] && [ "$(sha "$dest/$version/$file")" = "$hash" ]; then
  echo "Xray $version for $system $arch is already in $dest/$version."
  exit 0
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 3 -o "$tmp/xray.zip" "https://github.com/XTLS/Xray-core/releases/download/v$version/$zip.zip"
unzip -q "$tmp/xray.zip" xray -d "$tmp"
got=$(sha "$tmp/xray")
[ "$got" = "$hash" ] || { echo "The $zip hash $got does not match the pinned $hash" >&2; exit 1; }

mkdir -p "$dest/$version"
install -m 755 "$tmp/xray" "$dest/$version/$file"
echo "Xray $version for $system $arch is in $dest/$version, hash checked."
