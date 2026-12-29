// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

// Builds the Android app's map (assets/world.bin) and flags (assets/flags, and square in assets/coins). The packages it reads stay out of the repo:
//   npm install --prefix <folder> world-atlas@2 topojson-client topojson-simplify i18n-iso-countries flag-icons sharp
//   node scripts/android-world.mjs <folder>
import fs from 'node:fs'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

if (!process.argv[2]) throw new Error('Name the folder that holds the packages')
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const assets = path.join(root, 'android/app/src/main/assets')
const from = path.resolve(process.argv[2])
const load = createRequire(path.join(from, 'package.json'))
const { presimplify, simplify } = load('topojson-simplify')
const iso = load('i18n-iso-countries')
const sharp = load('sharp')

// Web Mercator over 0..65535 on both axes, with the poles cut off.
const SIZE = 65535
const px = ([lon, lat]) => {
  const at = Math.max(-60, Math.min(83.7, lat)) * Math.PI / 180
  return [Math.round((lon + 180) / 360 * SIZE), Math.round((.5 - Math.log(Math.tan(Math.PI / 4 + at / 2)) / (2 * Math.PI)) * SIZE)]
}

const world = simplify(presimplify(JSON.parse(fs.readFileSync(path.join(from, 'node_modules/world-atlas/countries-10m.json'), 'utf8'))), .0015)
const shapes = world.objects.countries.geometries.filter((g) => g.arcs?.length && g.properties.name !== 'Antarctica')
const polygons = (g) => g.type === 'Polygon' ? [g.arcs] : g.arcs
const arc = (i) => {
  const line = world.arcs[i < 0 ? ~i : i]
  return i < 0 ? [...line].reverse() : line
}
/** Points past the date line go on beyond the edge instead of jumping to the other side. */
const unbroken = (line) => {
  let shift = 0
  return line.map(([x, y], n) => {
    if (n && Math.abs(x - line[n - 1][0]) > SIZE / 2) shift += x < line[n - 1][0] ? SIZE : -SIZE
    return [x + shift, y]
  })
}
const ring = (arcs) => unbroken(arcs.flatMap((i, n) => arc(i).slice(n ? 1 : 0)).map(px))
const area = (r) => Math.abs(r.reduce((sum, [x, y], i) => sum + x * r[(i + 1) % r.length][1] - r[(i + 1) % r.length][0] * y, 0) / 2)

/** The point farthest inside a ring, where a pin sits well. */
function middle(r) {
  const xs = r.map((p) => p[0]), ys = r.map((p) => p[1])
  let [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const box = [x1 - x0, y1 - y0]
  const depth = (x, y) => {
    let inside = false, near = Infinity
    for (let i = 0, j = r.length - 1; i < r.length; j = i++) {
      const [ax, ay] = r[i], [bx, by] = r[j]
      if (ay > y !== by > y && x < (bx - ax) * (y - ay) / (by - ay) + ax) inside = !inside
      const dx = bx - ax, dy = by - ay
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)))
      near = Math.min(near, Math.hypot(ax + t * dx - x, ay + t * dy - y))
    }
    return inside ? near : -near
  }
  let best = [(x0 + x1) / 2, (y0 + y1) / 2]
  for (let pass = 0; pass < 5; pass++) {
    let deep = -Infinity
    for (let i = 0; i <= 24; i++) for (let j = 0; j <= 24; j++) {
      const x = x0 + (x1 - x0) * i / 24, y = y0 + (y1 - y0) * j / 24, d = depth(x, y)
      if (d > deep) [deep, best] = [d, [x, y]]
    }
    const w = (x1 - x0) / 8, h = (y1 - y0) / 8
    ;[x0, x1, y0, y1] = [best[0] - w, best[0] + w, best[1] - h, best[1] + h]
  }
  return { at: best.map(Math.round), box }
}

const bytes = []
const number = (n) => {
  for (; n > 127; n >>>= 7) bytes.push(n & 127 | 128)
  bytes.push(n)
}
const signed = (n) => number(n < 0 ? -n * 2 - 1 : n * 2)

const owners = world.arcs.map(() => new Set())
shapes.forEach((g, n) => polygons(g).flat(2).forEach((i) => owners[i < 0 ? ~i : i].add(n)))
const used = owners.flatMap((o, i) => o.size ? [i] : [])
const place = new Map(used.map((i, n) => [i, n]))

// A ring that starts at the date line and goes west moves a turn east, back onto the map.
const moved = new Set()
for (const r of shapes.flatMap(polygons).flat()) {
  const xs = ring(r).map((p) => p[0])
  if ((Math.min(...xs) + Math.max(...xs)) / 2 < 0) moved.add(r[0] < 0 ? ~r[0] : r[0])
}

number(used.length)
for (const i of used) {
  const line = unbroken(world.arcs[i].map(px)).map(([x, y]) => [moved.has(i) ? x + SIZE : x, y]).filter((p, n, all) => !n || n === all.length - 1 || p[0] !== all[n - 1][0] || p[1] !== all[n - 1][1])
  number(line.length)
  // A border between two countries is drawn as a line, a coast isn't.
  number(owners[i].size > 1 ? 1 : 0)
  line.forEach(([x, y], n) => {
    signed(n ? x - line[n - 1][0] : x)
    signed(n ? y - line[n - 1][1] : y)
  })
}
number(shapes.length)
for (const g of shapes) {
  const code = iso.numericToAlpha2(g.id ?? '') ?? { Kosovo: 'XK' }[g.properties.name] ?? '--'
  for (const c of code) bytes.push(c.charCodeAt(0))
  const rings = polygons(g)
  const { at, box } = middle(rings.map((p) => ring(p[0])).sort((a, b) => area(b) - area(a))[0])
  ;[(at[0] + SIZE) % SIZE, at[1], ...box].forEach((n) => number(Math.round(n)))
  number(rings.flat().length)
  for (const r of rings.flat()) {
    number(r.length)
    for (const i of r) number(place.get(i < 0 ? ~i : i) * 2 + (i < 0 ? 1 : 0))
  }
}
fs.writeFileSync(path.join(assets, 'world.bin'), Buffer.from(bytes))

const flags = path.join(from, 'node_modules/flag-icons/flags/4x3')
fs.mkdirSync(path.join(assets, 'flags'), { recursive: true })
fs.mkdirSync(path.join(assets, 'coins'), { recursive: true })
// Iran's flag is only its three colours, without an emblem or writing.
const plain = { 'ir.svg': '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 4 3"><path fill="#239f40" d="M0 0h4v1H0z"/><path fill="#fff" d="M0 1h4v1H0z"/><path fill="#da0000" d="M0 2h4v1H0z"/></svg>' }
let drawn = 0, size = 0
for (const f of fs.readdirSync(flags).filter((f) => /^[a-z]{2}\.svg$/.test(f) && f !== 'xx.svg')) {
  const to = path.join(assets, 'flags', f.replace('.svg', '.webp'))
  await sharp(plain[f] ? Buffer.from(plain[f]) : path.join(flags, f), { density: 72 }).resize(128, 96, { fit: 'fill' }).webp({ quality: 88, effort: 6 }).toFile(to)
  // Square art for the round ones, so nothing is cut off. Lossless where that costs little.
  const coin = await sharp(plain[f] ? Buffer.from(plain[f]) : path.join(flags, '../1x1', f), { density: 300 }).resize(192, 192, { fit: 'fill' }).flatten({ background: '#fff' }).png().toBuffer()
  const exact = await sharp(coin).webp({ lossless: true, effort: 6 }).toBuffer()
  const small = await sharp(coin).webp({ quality: 90, effort: 6, smartSubsample: true }).toBuffer()
  fs.writeFileSync(path.join(assets, 'coins', f.replace('.svg', '.webp')), exact.length <= small.length * 1.3 ? exact : small)
  drawn++
  size += fs.statSync(to).size
}
console.log(`${shapes.length} countries, ${used.length} lines, ${world.arcs.reduce((n, a) => n + a.length, 0)} points, ${bytes.length} bytes; ${drawn} flags, ${size} bytes`)
