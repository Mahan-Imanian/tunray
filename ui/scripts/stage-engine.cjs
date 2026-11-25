// Builds vpnd and copies it where the Tauri bundler expects the sidecar.
const { execSync } = require('child_process')
const fs = require('fs')
const path = require('path')
const core = path.resolve(__dirname, '../../core')
execSync('cargo build --release -p vpnd', { cwd: core, stdio: 'inherit' })
const out = path.resolve(__dirname, '../src-tauri/binaries')
fs.mkdirSync(out, { recursive: true })
fs.copyFileSync(path.join(core, 'target/release/vpnd.exe'), path.join(out, 'vpnd-x86_64-pc-windows-msvc.exe'))
