// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Builds vpnd and vpn-svc and copies them where the Tauri bundler expects the sidecars.
const { execSync } = require('child_process')
const fs = require('fs')
const path = require('path')
const core = path.resolve(__dirname, '../../core')
execSync('cargo build --release -p vpnd -p vpn-svc', { cwd: core, stdio: 'inherit' })
const out = path.resolve(__dirname, '../src-tauri/binaries')
fs.mkdirSync(out, { recursive: true })
for (const bin of ['tunrayd', 'tunray-svc']) {
  fs.copyFileSync(path.join(core, `target/release/${bin}.exe`), path.join(out, `${bin}-x86_64-pc-windows-msvc.exe`))
}
