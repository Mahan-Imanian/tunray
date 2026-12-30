// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { countryNamed, countryOf } from './country.ts'

/** The world's width in the units of world.bin, which scripts/android-world.mjs writes. */
export const SIZE = 65535

/** A country. `x` and `y` are a point well inside its largest part, `w` and `h` how large that part is. */
export type Country = { code: string; x: number; y: number; w: number; h: number; rings: number[][] }
export type World = { countries: Country[]; borders: number[][] }

export function readWorld(data: Uint8Array): World {
  let at = 0
  const number = () => {
    let n = 0
    for (let shift = 0; ; shift += 7) {
      const b = data[at++]
      n |= (b & 127) << shift
      if (b < 128) return n
    }
  }
  const signed = () => {
    const n = number()
    return n & 1 ? -(n + 1) / 2 : n / 2
  }
  const borders: number[][] = []
  const lines = Array.from({ length: number() }, () => {
    const points = number()
    const shared = number() === 1
    const line: number[] = []
    let x = 0
    let y = 0
    for (let i = 0; i < points; i++) line.push((x += signed()), (y += signed()))
    if (shared) borders.push(line)
    return line
  })
  const countries = Array.from({ length: number() }, () => {
    const code = String.fromCharCode(data[at++], data[at++])
    const [x, y, w, h] = [number(), number(), number(), number()]
    const rings = Array.from({ length: number() }, () => {
      const ring: number[] = []
      for (let parts = number(); parts > 0; parts--) {
        const ref = number()
        const line = lines[ref >> 1]
        const n = line.length / 2
        const back = ref & 1
        // The line goes on from where the ring is, on the same side of the date line.
        const shift = ring.length ? Math.round((ring[ring.length - 2] - line[back ? 2 * n - 2 : 0]) / SIZE) * SIZE : 0
        for (let i = ring.length ? 1 : 0; i < n; i++) {
          const p = 2 * (back ? n - 1 - i : i)
          ring.push(line[p] + shift, line[p + 1])
        }
      }
      return ring
    })
    return { code, x, y, w, h, rings }
  })
  return { countries, borders }
}

/** The shorter way around the world. */
export const wrapped = (d: number) => d - Math.round(d / SIZE) * SIZE

/** The middle of the view in world units, and pixels for each unit. */
export type View = { x: number; y: number; k: number }
type Place = { x: number; y: number }

/** How much of the world is in sight at most, as a share of its width. */
const NEAR = 0.26

/** Looks at the user's country, stepping back until every server's country is in sight too. */
export function viewOf(home: Place | undefined, spots: Place[], w: number, h: number): View {
  const all = home ? [home, ...spots] : spots
  if (!all.length) return { x: SIZE * 0.54, y: SIZE * 0.4, k: Math.max(w / SIZE, h / (SIZE * 0.62)) }
  const xs = all.map((p) => wrapped(p.x - all[0].x))
  const ys = all.map((p) => p.y)
  const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)]
  const room = (size: number, pad: number) => Math.max(size - 2 * pad, size * 0.4)
  const k = Math.min(Math.max(w, h) / (SIZE * NEAR), room(w, Math.min(80, w * 0.17)) / (x1 - x0 || 1), room(h, Math.min(90, h * 0.22)) / (y1 - y0 || 1))
  return { x: all[0].x + (x0 + x1) / 2, y: (y0 + y1) / 2, k: Math.max(k, w / SIZE) }
}

/** The countries named in pasted links, with how many servers each has, most first. */
export function linkCountries(text: string): [string, number][] {
  const found = new Map<string, number>()
  for (const [, scheme, rest] of text.matchAll(/(?:^|\s)([a-z][a-z0-9+.-]{1,30}):\/\/(\S+)/gi)) {
    let name = ''
    try {
      if (scheme.toLowerCase() === 'vmess' && !rest.includes('#')) {
        const raw = atob(rest.replace(/-/g, '+').replace(/_/g, '/'))
        name = String(JSON.parse(new TextDecoder().decode(Uint8Array.from(raw, (c) => c.charCodeAt(0)))).ps ?? '')
      } else name = decodeURIComponent(rest.split('#').slice(1).join('#'))
    } catch {
      continue
    }
    const code = countryOf(name) ?? countryNamed(name)
    if (code) found.set(code, (found.get(code) ?? 0) + 1)
  }
  return [...found].sort((a, b) => b[1] - a[1])
}
