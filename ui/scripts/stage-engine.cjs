// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Builds vpnd and vpn-svc and copies them where the Tauri bundler expects the sidecars.
const { execFileSync } = require('child_process')
const fs = require('fs')
const path = require('path')
const core = path.resolve(__dirname, '../../core')
const stage = path.resolve(__dirname, '../src-tauri/binaries')
const target = path.resolve(core, process.env.CARGO_TARGET_DIR || 'target')
const bins = ['tunrayd', 'tunray-svc']

/** Builds the engine for `triple`, or for this computer without one, and returns the folder the programs are in. */
function build(triple) {
  execFileSync('cargo', ['build', '--release', '-p', 'vpnd', '-p', 'vpn-svc', ...(triple ? ['--target', triple] : [])], { cwd: core, stdio: 'inherit' })
  return path.join(target, triple ?? '', 'release')
}

if (process.platform === 'win32') {
  const host = `${process.arch === 'arm64' ? 'aarch64' : 'x86_64'}-pc-windows-msvc`
  const triple = process.env.TAURI_ENV_TARGET_TRIPLE || host
  const out = build(triple === host ? undefined : triple)
  fs.mkdirSync(stage, { recursive: true })
  for (const bin of bins) fs.copyFileSync(path.join(out, `${bin}.exe`), path.join(stage, `${bin}-${triple}.exe`))
} else {
  // The packages take everything from one folder: /usr/libexec/tunray on Linux, Contents/Resources/engine on macOS.
  const mac = process.platform === 'darwin'
  const host = process.arch === 'arm64' ? 'aarch64' : 'x86_64'
  const asked = process.env.TAURI_ENV_ARCH || host
  const archs = asked === 'universal' ? ['aarch64', 'x86_64'] : [asked]
  const triple = (arch) => `${arch}-${mac ? 'apple-darwin' : 'unknown-linux-gnu'}`
  const outs = archs.map((arch) => build(archs.length === 1 && arch === host ? undefined : triple(arch)))
  const dir = path.join(stage, mac ? 'macos' : 'linux')
  fs.rmSync(dir, { recursive: true, force: true })
  fs.mkdirSync(dir, { recursive: true })
  for (const bin of bins) {
    const to = path.join(dir, bin)
    if (outs.length === 1) fs.copyFileSync(path.join(outs[0], bin), to)
    else execFileSync('lipo', ['-create', '-output', to, ...outs.map((o) => path.join(o, bin))], { stdio: 'inherit' })
    if (mac) execFileSync('codesign', ['--force', '--sign', '-', to], { stdio: 'inherit' })
  }
  for (const arch of archs) execFileSync(path.resolve(__dirname, '../../scripts/fetch-cores.sh'), [mac ? 'macos' : 'linux', arch], { stdio: 'inherit' })
  const cores = path.join(core, 'cores')
  const wanted = mac ? ['xray-arm64', 'xray-x86_64'] : ['xray']
  for (const name of fs.readdirSync(cores)) {
    // OpenVPN is a package of its own on Linux. For macOS, scripts/build-openvpn-macos.sh makes it.
    const files = name.startsWith('openvpn-') ? (mac ? ['openvpn', 'LICENSE.txt'] : []) : wanted
    for (const file of files) {
      const from = path.join(cores, name, file)
      if (!fs.existsSync(from)) continue
      fs.mkdirSync(path.join(dir, 'cores', name), { recursive: true })
      fs.copyFileSync(from, path.join(dir, 'cores', name, file))
    }
  }
}
