// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Stops a release whose folder misses a file, or holds one nobody expects: node scripts/check-release.mjs <folder>
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.argv[2]
const { version } = JSON.parse(readFileSync(join(import.meta.dirname, '../ui/src-tauri/tauri.conf.json'), 'utf8'))
const expected = [
  ...['x64', 'x86', 'arm64'].flatMap((cpu) => [`TunRay_${version}_${cpu}-setup.exe`, `TunRay_${version}_${cpu}-portable.zip`]),
  ...['amd64.deb', 'arm64.deb', 'amd64.AppImage', 'aarch64.AppImage'].map((end) => `TunRay_${version}_${end}`),
  ...['x86_64', 'aarch64'].map((cpu) => `TunRay-${version}-1.${cpu}.rpm`),
  ...['universal.dmg', 'universal.app.tar.gz'].map((end) => `TunRay_${version}_${end}`),
  ...['universal', 'arm64', 'armv7', 'x86_64', 'x86'].map((cpu) => `TunRay_${version}_android-${cpu}.apk`),
  'openvpn-2.6.23.tar.gz',
  'openvpn-macos-sources.tar.gz',
  'latest.json',
  'SHA256SUMS.txt',
]
const found = readdirSync(dir)
const missing = expected.filter((f) => !found.includes(f) || statSync(join(dir, f)).size === 0)
const extra = found.filter((f) => !expected.includes(f))
for (const f of missing) console.error(`::error::${f} is missing or empty`)
for (const f of extra) console.error(`::error::${f} isn't expected in a release`)
if (missing.length || extra.length) process.exit(1)
console.log(`All ${expected.length} files are there`)
