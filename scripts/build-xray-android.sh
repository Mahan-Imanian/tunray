#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
#
# Xray for the four Android CPU types, into $XRAY_ANDROID (or core/cores-android). The 64-bit ones are Xray's own
# release builds. Xray publishes none for 32-bit phones, so those two are built from the same commit.
# Needs Go 1.27.5 and $NDK pointing at NDK r28c. scripts/stage-android.sh checks the results against the pinned sums.
# Those were made on Windows: the Linux and Mac compilers leave another tag in the files, so theirs don't match.
set -euo pipefail
version=26.12.31
commit=b1ed35bdafa1625a8764fe8df95009fc66df0841
cd "$(dirname "$0")/.."
out=${XRAY_ANDROID:-core/cores-android}
mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# Git Bash on GitHub's Windows machines has no unzip. Windows' own tar reads zip files.
unpack() {
  if command -v unzip > /dev/null; then unzip -p "$1" xray; else "$(cygpath "$SYSTEMROOT")/System32/tar.exe" -xOf "$(cygpath -w "$1")" xray; fi
}
for pair in arm64-v8a:arm64-v8a amd64:x86_64; do
  curl -fsSL -o "$work/xray.zip" "https://github.com/XTLS/Xray-core/releases/download/v$version/Xray-android-${pair%%:*}.zip"
  unpack "$work/xray.zip" > "$out/xray-${pair##*:}"
done

# With the line endings of the pinned builds.
git -c core.autocrlf=true clone -q --depth 1 --branch "v$version" https://github.com/XTLS/Xray-core "$work/src"
cd "$work/src"
[ "$(git rev-parse HEAD)" = "$commit" ] || { echo "v$version isn't the commit this was pinned to" >&2; exit 1; }
tools=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
ext=; case "$(uname -s)" in MINGW*|MSYS*) ext=.cmd ;; esac
build() {
  CGO_ENABLED=1 GOOS=android GOTOOLCHAIN=local GOARCH=$1 GOARM=$2 CC="$tools/$3$ext" go build -o "$out/xray-$4" -trimpath -buildvcs=false \
    -gcflags="all=-l=4" -ldflags="-X github.com/xtls/xray-core/core.build=$commit -s -w -buildid= -checklinkname=0 -extldflags=-Wl,--pack-dyn-relocs=android" ./main
}
build arm 7 armv7a-linux-androideabi24-clang armeabi-v7a
build 386 "" i686-linux-android24-clang x86
sha256sum "$out"/xray-*
