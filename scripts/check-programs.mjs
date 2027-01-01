// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Compares the programs inside finished packages with the hashes the engine pins. The engine starts no others, and
// packaging tools may strip or sign what they pack. Each folder holds one unpacked package:
// node scripts/check-programs.mjs <windows|linux|macos|android> <x86_64|x86|aarch64|all> <folder>...
import { createHash } from 'node:crypto'
import { readFileSync, readdirSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

const ABI = { aarch64: 'arm64-v8a', arm: 'armeabi-v7a', x86_64: 'x86_64', x86: 'x86' }
const core = join(import.meta.dirname, '../core/crates/vpn-core/src')
const xraySource = readFileSync(join(core, 'xray/core.rs'), 'utf8')
const openvpnSource = readFileSync(join(core, 'openvpn.rs'), 'utf8')

const find = (text, pattern, what) => {
  const m = text.match(pattern)
  if (!m) throw new Error(`The engine pins no ${what}`)
  return m[1]
}

function xray(system, arch) {
  const cfg = system === 'windows' ? 'windows' : `target_os = "${system}"`
  return find(xraySource, new RegExp(`all\\(${cfg}, target_arch = "${arch}"\\)\\)\\]\\s*pub const PINNED[^=]*= &\\[\\("[\\d.]+", "([0-9a-f]{64})"\\)\\]`), `Xray for ${system} ${arch}`)
}

/** What a package has to hold, by file name. */
function pins(system, arch) {
  if (system === 'linux') return { xray: xray(system, arch) }
  if (system === 'macos') return { 'xray-arm64': xray(system, 'aarch64'), 'xray-x86_64': xray(system, 'x86_64') }
  if (system !== 'windows') throw new Error(`No such system: ${system}`)
  const openvpn = find(openvpnSource, new RegExp(`all\\(windows, target_arch = "${arch}"\\)\\)\\]\\s*pub const FILES[^=]*= &\\[([^;]*)\\];`), `OpenVPN for ${system} ${arch}`)
  const files = Object.fromEntries([...openvpn.matchAll(/\("([^"]+)", "([0-9a-f]{64})"\)/g)].map(([, name, hash]) => [name, hash]))
  if (!files['openvpn.exe']) throw new Error('The engine pins no openvpn.exe')
  const wintun = {
    x86: /WINTUN_SHA256[^{]*"x86"\) \{\s*"([0-9a-f]{64})"/,
    aarch64: /WINTUN_SHA256[\s\S]*?"aarch64"\) \{\s*"([0-9a-f]{64})"/,
    x86_64: /WINTUN_SHA256[\s\S]*?\} else \{\s*"([0-9a-f]{64})"/,
  }[arch]
  return { 'xray.exe': xray(system, arch), 'wintun.dll': find(xraySource, wintun, 'Wintun'), ...files }
}

const [system, arch, ...folders] = process.argv.slice(2)
if (!folders.length) throw new Error('Name a system, a processor and at least one folder')
let wrong = 0
for (const folder of folders) {
  const files = readdirSync(folder, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).map((f) => join(f.parentPath, f.name))
  let checks
  if (system === 'android') {
    const wanted = arch === 'all' ? Object.keys(ABI) : [arch]
    checks = wanted.map((a) => [`${ABI[a]}/libxray.so`, xray(system, a), files.filter((f) => basename(f) === 'libxray.so' && basename(dirname(f)) === ABI[a])])
  } else {
    checks = Object.entries(pins(system, arch)).map(([name, hash]) => [name, hash, files.filter((f) => basename(f) === name)])
  }
  for (const [name, hash, found] of checks) {
    const got = found.map((f) => createHash('sha256').update(readFileSync(f)).digest('hex'))
    if (got.length && got.every((h) => h === hash)) {
      console.log(`ok     ${folder}: ${name}`)
      continue
    }
    wrong++
    console.log(`::error::${folder}: ${name} ${got.length ? `is ${got.join(', ')}, not the pinned ${hash}` : 'is missing'}`)
  }
}
if (wrong) process.exit(1)
