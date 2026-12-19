#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
#
# The Rust engine for the four Android CPU types. Needs $NDK pointing at NDK r28c and the Rust targets
# aarch64-linux-android, armv7-linux-androideabi, x86_64-linux-android and i686-linux-android.
set -euo pipefail
cd "$(dirname "$0")/../core"
tools=$(echo "$NDK"/toolchains/llvm/prebuilt/*/bin)
ext=; case "$(uname -s)" in MINGW*|MSYS*) ext=.cmd ;; esac
for pair in aarch64-linux-android:aarch64-linux-android armv7-linux-androideabi:armv7a-linux-androideabi x86_64-linux-android:x86_64-linux-android i686-linux-android:i686-linux-android; do
  target=${pair%%:*}
  clang=$tools/${pair##*:}24-clang$ext
  under=${target//-/_}
  export "CC_$under=$clang" "AR_$under=$tools/llvm-ar" "CARGO_TARGET_${under^^}_LINKER=$clang"
  cargo build --release -p vpn-android --target "$target"
done
