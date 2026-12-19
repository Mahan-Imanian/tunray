#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
# Copyright 2026 Mahan Imanian. See LICENSE.
#
# Puts the engine and Xray for all four CPU types where Gradle packs them, with the translations and licences.
# Needs the builds of `cargo build --release -p vpn-android` in $CARGO_TARGET_DIR (or core/target) and the cores of
# scripts/build-xray-android.sh in $XRAY_ANDROID (or core/cores-android).
set -euo pipefail
cd "$(dirname "$0")/.."
engines=${CARGO_TARGET_DIR:-core/target}
cores=${XRAY_ANDROID:-core/cores-android}
app=android/app/src/main
for pair in aarch64-linux-android:arm64-v8a armv7-linux-androideabi:armeabi-v7a x86_64-linux-android:x86_64 i686-linux-android:x86; do
  target=${pair%%:*} abi=${pair##*:}
  mkdir -p "$app/jniLibs/$abi"
  # The engine refuses to run an Xray other than the one it was built for.
  sum=$(sha256sum "$cores/xray-$abi" | cut -c1-64)
  grep -q "$sum" core/crates/vpn-core/src/xray/core.rs || { echo "xray-$abi isn't the pinned build: $sum" >&2; exit 1; }
  cp "$engines/$target/release/libtunray.so" "$app/jniLibs/$abi/libtunray.so"
  cp "$cores/xray-$abi" "$app/jniLibs/$abi/libxray.so"
done
node scripts/android-strings.mjs
cp THIRD-PARTY-NOTICES.md "$app/assets/licences.txt"
echo staged
