// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// Builds the Android app's dictionaries from the texts its code uses: the Windows app's locales first, then
// android/i18n/<lang>.json for words only the phone has. Fails when a text has no translation.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const code = path.join(root, 'android/app/src/main/java')
const out = path.join(root, 'android/app/src/main/assets/i18n')

const files = fs.readdirSync(code, { recursive: true }).filter((f) => f.endsWith('.kt')).map((f) => fs.readFileSync(path.join(code, f), 'utf8'))
const used = new Set()
for (const text of files) for (const m of text.matchAll(/\bt\("((?:[^"\\]|\\.)*)"/g)) used.add(JSON.parse(`"${m[1]}"`))
// Texts that reach t() from the engine: preset names and the errors a phone can show.
const engine = fs.readFileSync(path.join(root, 'core/crates/vpn-core/src/routing.rs'), 'utf8')
const updates = fs.readFileSync(path.join(root, 'core/crates/vpnd/src/daemon/app_update.rs'), 'utf8')
const extra = [...engine.matchAll(/(?:name|description): "([^"]+)"/g), ...updates.matchAll(/^const \w+: &str = "([^"]+)"/gm)].map((m) => m[1])

let missing = 0
fs.mkdirSync(out, { recursive: true })
for (const lang of ['fa', 'ru', 'zh']) {
  const { default: desktop } = await import(pathToFileURL(path.join(root, `ui/src/app/locales/${lang}.ts`)))
  const own = JSON.parse(fs.readFileSync(path.join(root, `android/i18n/${lang}.json`), 'utf8'))
  const words = {}
  // Engine sentences can't be listed from the code, so short desktop entries without holes come along for them.
  for (const [k, v] of Object.entries(desktop)) if (!k.includes('{') && /[.]$/.test(k) === false && k.length > 24) words[k] = v
  for (const k of [...used, ...extra]) {
    const v = own[k] ?? desktop[k]
    if (v) words[k] = v
    else {
      missing++
      console.error(`${lang}: no translation for ${JSON.stringify(k)}`)
    }
  }
  fs.writeFileSync(path.join(out, `${lang}.json`), JSON.stringify(words))
}
console.log(`${used.size} texts, ${missing} translations missing`)
if (missing) process.exit(1)
