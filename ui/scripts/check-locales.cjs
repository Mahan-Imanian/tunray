// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Checks the translations: every fixed text the app passes to t() has a Persian, Russian and Chinese entry,
// each entry keeps the {placeholders} of its English text, and Persian uses the same digits as the numbers beside it.
const fs = require('fs')
const path = require('path')
const { pathToFileURL } = require('url')

const app = path.join(__dirname, '..', 'src', 'app')
const TEXT = /(?<![\w.])t\(\s*('(?:[^'\\\n]|\\.)*'|"(?:[^"\\\n]|\\.)*")/g

const used = new Map()
for (const name of fs.readdirSync(app, { recursive: true })) {
  if (!/\.tsx?$/.test(name) || name.startsWith('locales')) continue
  const src = fs.readFileSync(path.join(app, name), 'utf8')
  for (const m of src.matchAll(TEXT)) {
    const text = new Function(`return ${m[1]}`)()
    if (!used.has(text)) used.set(text, `${name}:${src.slice(0, m.index).split('\n').length}`)
  }
}

const vars = (s) => [...new Set(s.match(/\{\w+\}/g) ?? [])].sort().join(' ')
async function main() {
  const fail = []
  for (const lang of ['fa', 'ru', 'zh']) {
    const dict = (await import(pathToFileURL(path.join(app, 'locales', `${lang}.ts`)))).default
    for (const [text, where] of used) if (!Object.hasOwn(dict, text)) fail.push(`${lang}: no translation for ${JSON.stringify(text)} (${where})`)
    for (const [text, out] of Object.entries(dict)) {
      if (vars(text) !== vars(out)) fail.push(`${lang}: ${JSON.stringify(text)} has other placeholders in its translation`)
      if (/[۰-۹٠-٩]/.test(out)) fail.push(`${lang}: ${JSON.stringify(text)} is written with other digits than the rest of the app`)
    }
  }
  if (fail.length) {
    console.error(fail.join('\n'))
    process.exit(1)
  }
  console.log(`${used.size} texts, all translated`)
}
main()
