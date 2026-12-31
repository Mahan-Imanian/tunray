// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Writes latest.json, which the app reads to find its update. Every file it names must be in the folder with its
// signature: node scripts/update-manifest.mjs <folder> <owner/repo> [tag]
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const [dir, repo, tag] = process.argv.slice(2)
const root = join(import.meta.dirname, '..')
const { version } = JSON.parse(readFileSync(join(root, 'ui/src-tauri/tauri.conf.json'), 'utf8'))
if (tag && tag !== `v${version}`) throw new Error(`Tag ${tag} does not match version ${version} in tauri.conf.json`)

const mac = `TunRay_${version}_universal.app.tar.gz`
const files = {
  'windows-x86_64': `TunRay_${version}_x64-setup.exe`,
  'windows-i686': `TunRay_${version}_x86-setup.exe`,
  'windows-aarch64': `TunRay_${version}_arm64-setup.exe`,
  'darwin-aarch64': mac,
  'darwin-x86_64': mac,
  'linux-x86_64-deb': `TunRay_${version}_amd64.deb`,
  'linux-x86_64-rpm': `TunRay-${version}-1.x86_64.rpm`,
  'linux-x86_64-appimage': `TunRay_${version}_amd64.AppImage`,
  'linux-aarch64-deb': `TunRay_${version}_arm64.deb`,
  'linux-aarch64-rpm': `TunRay-${version}-1.aarch64.rpm`,
  'linux-aarch64-appimage': `TunRay_${version}_aarch64.AppImage`,
}
const platforms = Object.fromEntries(
  Object.entries(files).map(([target, name]) => {
    for (const f of [name, `${name}.sig`]) if (!existsSync(join(dir, f))) throw new Error(`${f} is missing`)
    return [target, { signature: readFileSync(join(dir, `${name}.sig`), 'utf8').trim(), url: `https://github.com/${repo}/releases/download/v${version}/${name}` }]
  }),
)
const manifest = { version, notes: readFileSync(join(root, 'docs/release-notes.md'), 'utf8'), pub_date: new Date().toISOString().replace(/\.\d+Z$/, 'Z'), platforms }
writeFileSync(join(dir, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`)
