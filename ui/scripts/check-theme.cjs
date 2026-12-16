// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
// Checks the theme tokens in src/app/style.ts: no colour outside the token blocks,
// the same tokens in dark and light, and no var() that nothing defines.
const fs = require('fs')
const path = require('path')

const root = path.join(__dirname, '..')
const css = fs.readFileSync(path.join(root, 'src/app/style.ts'), 'utf8')
const fail = []

const start = css.indexOf('/* theme:dark */')
const mid = css.indexOf('/* theme:light */')
const end = css.indexOf('/* theme:end */')
if (start < 0 || mid < start || end < mid) {
  console.error('style.ts: the theme:dark, theme:light and theme:end markers are missing or out of order')
  process.exit(1)
}

const COLOUR = /#[0-9a-fA-F]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(|(?<![\w-])(?:white|black)(?![\w-])/g
const outside = css.slice(0, start) + css.slice(end)
for (const m of outside.matchAll(COLOUR)) {
  const line = css.slice(0, m.index < start ? m.index : m.index + (end - start)).split('\n').length
  fail.push(`style.ts:${line}: colour literal ${m[0]} outside the token blocks`)
}

// The main token rule in each block is the one with color-scheme in it.
function tokens(block) {
  const rule = block.slice(block.indexOf('color-scheme:'))
  const body = rule.slice(0, rule.indexOf('}'))
  return new Map([...body.matchAll(/--([\w-]+):([^;]+);/g)].map((m) => [m[1], m[2].trim()]))
}
const dark = tokens(css.slice(start, mid))
const light = tokens(css.slice(mid, end))
for (const k of dark.keys()) if (!light.has(k) && !k.startsWith('md-ease')) fail.push(`--${k} has no light value`)
for (const k of light.keys()) if (!dark.has(k)) fail.push(`--${k} has no dark value`)

// Every var(--x) used by the app must be defined somewhere.
const index = fs.readFileSync(path.join(root, 'src/index.css'), 'utf8')
const defined = new Set([...(css + index).matchAll(/--([\w-]+)\s*:/g)].map((m) => m[1]))
// Set by libraries or inline styles at run time.
for (const k of ['width', 'initial-height', 'pct', 'anchor-width', 'available-height']) defined.add(k)
function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(dir, e.name)) : /\.tsx?$/.test(e.name) ? [path.join(dir, e.name)] : []))
}
for (const f of walk(path.join(root, 'src/app'))) {
  const text = fs.readFileSync(f, 'utf8')
  for (const m of text.matchAll(/var\(--([\w-]+)/g)) {
    if (!defined.has(m[1])) fail.push(`${path.relative(root, f)}: var(--${m[1]}) is not defined`)
  }
}

if (fail.length) {
  console.error(fail.join('\n'))
  process.exit(1)
}
console.log(`theme ok: ${dark.size} tokens in dark and light, no colour literals outside the token blocks`)
