// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// check-android-xray.mjs <apk>...: compares the Xray inside finished APKs with the hashes the engine pins, and looks
// for the engine beside it. The engine starts no other Xray, so an APK with a changed one can't connect at all.

import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { inflateRawSync } from 'node:zlib'

const ARCH = { aarch64: 'arm64-v8a', x86_64: 'x86_64', arm: 'armeabi-v7a', x86: 'x86' }
const source = readFileSync(new URL('../core/crates/vpn-core/src/xray/core.rs', import.meta.url), 'utf8')
const pins = {}
for (const [, arch, hash] of source.matchAll(/target_os = "android", target_arch = "(\w+)"\)\)\]\s*pub const PINNED[^=]*= &\[\("[^"]+", "([0-9a-f]{64})"\)\]/g)) pins[ARCH[arch]] = hash
if (Object.keys(pins).length !== 4) throw new Error('core.rs should pin four Android builds of Xray')

function* files(apk) {
  const zip = readFileSync(apk)
  let end = zip.length - 22
  while (end >= 0 && zip.readUInt32LE(end) !== 0x06054b50) end--
  if (end < 0) throw new Error(`${apk} isn't a zip file`)
  let at = zip.readUInt32LE(end + 16)
  for (let left = zip.readUInt16LE(end + 10); left > 0; left--) {
    const nameLength = zip.readUInt16LE(at + 28)
    const name = zip.toString('utf8', at + 46, at + 46 + nameLength)
    const [packed, local, entry] = [zip.readUInt16LE(at + 10) !== 0, zip.readUInt32LE(at + 42), at]
    yield [name, () => {
      const start = local + 30 + zip.readUInt16LE(local + 26) + zip.readUInt16LE(local + 28)
      const raw = zip.subarray(start, start + zip.readUInt32LE(entry + 20))
      return packed ? inflateRawSync(raw) : raw
    }]
    at += 46 + nameLength + zip.readUInt16LE(at + 30) + zip.readUInt16LE(at + 32)
  }
}

const apks = process.argv.slice(2)
if (!apks.length) throw new Error('name at least one APK')
let wrong = 0
const say = (ok, text) => {
  if (!ok) wrong++
  console.log(`${ok ? 'ok   ' : 'WRONG'} ${text}`)
}
for (const apk of apks) {
  const libs = new Map([...files(apk)].filter(([name]) => name.startsWith('lib/')))
  const abis = new Set([...libs.keys()].map((name) => name.split('/')[1]))
  if (!abis.size) say(false, `${apk} holds no programs`)
  for (const abi of abis) {
    const xray = libs.get(`lib/${abi}/libxray.so`)
    const hash = xray ? createHash('sha256').update(xray()).digest('hex') : 'no Xray'
    say(hash === pins[abi], `${apk} ${abi} ${hash}`)
    if (!libs.has(`lib/${abi}/libtunray.so`)) say(false, `${apk} ${abi} no engine`)
  }
}
if (wrong) process.exit(1)
