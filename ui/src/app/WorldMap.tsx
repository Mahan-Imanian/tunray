// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useMemo, useRef, useState } from 'react'
import { FlagIcon } from './Flag'
import { countryName, getLang, useLang } from './i18n'
import { useReduceMotion } from './motion'
import { useTheme } from './theme'
import { readWorld, SIZE, viewOf, wrapped, type View } from './world'

type Land = { code: string; x: number; y: number; w: number; h: number; path: Path2D }
type Drawn = { lands: Map<string, Land>; all: Path2D; borders: Path2D }

function pathOf(lines: number[][], close: boolean) {
  const path = new Path2D()
  for (const line of lines) {
    for (let i = 0; i < line.length; i += 2) if (i) path.lineTo(line[i], line[i + 1])
      else path.moveTo(line[i], line[i + 1])
    if (close) path.closePath()
  }
  return path
}

let loading: Promise<Drawn> | null = null
/** Inlined into its own chunk, since the app's security policy lets pages load scripts but not fetch files. */
const load = () =>
  (loading ??= import('../../../android/app/src/main/assets/world.bin?url&inline').then(({ default: url }) => {
    const raw = atob(url.slice(url.indexOf(',') + 1))
    const world = readWorld(Uint8Array.from(raw, (c) => c.charCodeAt(0)))
    const all = new Path2D()
    const lands = new Map<string, Land>()
    for (const { rings, ...c } of world.countries) {
      const path = pathOf(rings, true)
      all.addPath(path)
      lands.set(c.code, { ...c, path })
    }
    return { lands, all, borders: pathOf(world.borders, false) }
  }))

type Point = [number, number]
type Pin = { code: string; n: number; at: Point; box: { left: number; top: number }; side: Side }
type Side = 'above' | 'below' | 'right' | 'left'

const PILL = { w: 60, h: 32, gap: 13 }
const boxOf = (side: Side, [x, y]: Point, w: number) =>
  side === 'above' ? { left: x - w / 2, top: y - PILL.gap - PILL.h } : side === 'below' ? { left: x - w / 2, top: y + PILL.gap } : { left: side === 'right' ? x + PILL.gap : x - PILL.gap - w, top: y - PILL.h / 2 }

const bend = (a: Point, b: Point): Point => [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - Math.hypot(b[0] - a[0], b[1] - a[1]) * 0.18]
const ease = (p: number) => 1 - (1 - p) ** 3
const FLY = 900

/** The user's country, and a line to every country in `to`. It only moves while those change. */
export function WorldMap({ home, to }: { home: string | null; to: [string, number][] }) {
  const box = useRef<HTMLDivElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const [world, setWorld] = useState<Drawn | null>(null)
  const [size, setSize] = useState({ w: 0, h: 0 })
  const [fonts, setFonts] = useState(false)
  const theme = useTheme()
  const lang = useLang()
  const still = useReduceMotion()

  useEffect(() => {
    let on = true
    void load().then((w) => on && setWorld(w))
    void document.fonts.ready.then(() => on && setFonts(true))
    const ro = new ResizeObserver(([e]) => setSize({ w: Math.round(e.contentRect.width), h: Math.round(e.contentRect.height) }))
    ro.observe(box.current!)
    return () => {
      on = false
      ro.disconnect()
    }
  }, [])

  const key = to.map(([c, n]) => c + n).join()
  const scene = useMemo(() => {
    if (!world || !size.w || !size.h) return null
    const here = home ? world.lands.get(home) : undefined
    const spots = to.flatMap(([code, n]) => {
      const land = world.lands.get(code)
      return land && land !== here ? [{ land, n }] : []
    })
    const view = viewOf(here, spots.map((s) => s.land), size.w, size.h)
    const at = (p: { x: number; y: number }): Point => [size.w / 2 + wrapped(p.x - view.x) * view.k, size.h / 2 + (p.y - view.y) * view.k]
    const taken: [number, number, number, number][] = []
    if (here) {
      const [x, y] = at(here)
      taken.push([x - 26, y - 60, x + 26, y + 8])
    }
    for (const { land } of spots) {
      const [x, y] = at(land)
      taken.push([x - 7, y - 7, x + 7, y + 7])
    }
    const pins: Pin[] = []
    for (const { land, n } of spots) {
      const p = at(land)
      const w = n > 1 ? PILL.w : PILL.h
      for (const side of ['above', 'left', 'right', 'below'] as Side[]) {
        const b = boxOf(side, p, w)
        const r: (typeof taken)[number] = [b.left - 4, b.top - 4, b.left + w + 4, b.top + PILL.h + 4]
        if (r[0] < 4 || r[1] < 4 || r[2] > size.w - 4 || r[3] > size.h - 4 || taken.some((q) => r[0] < q[2] && r[2] > q[0] && r[1] < q[3] && r[3] > q[1])) continue
        taken.push(r)
        pins.push({ code: land.code, n, at: p, box: b, side })
        break
      }
    }
    return { view, here, hereAt: here && at(here), spots, pins, taken }
    // `to` is a new list on every key press, `key` changes only with what it says.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [world, size, home, key])

  const from = useRef<View | null>(null)
  const drawn = useRef(size)
  useEffect(() => {
    const el = canvas.current
    const g = el?.getContext('2d')
    if (!el || !g || !world || !scene) return
    const css = getComputedStyle(el)
    const ink = (name: string) => css.getPropertyValue(`--map-${name}`).trim()
    const accent = css.getPropertyValue('--accent-ink').trim()
    const dpr = devicePixelRatio
    el.width = size.w * dpr
    el.height = size.h * dpr
    const spaced = getLang() !== 'fa' && getLang() !== 'zh'
    const start = from.current
    const goal = scene.view
    const resized = drawn.current !== size
    drawn.current = size
    const moves = !!start && !resized && (start.x !== goal.x || start.y !== goal.y || start.k !== goal.k)

    const draw = (v: View, part: number) => {
      const place = (p: { x: number; y: number }): Point => [size.w / 2 + wrapped(p.x - v.x) * v.k, size.h / 2 + (p.y - v.y) * v.k]
      g.setTransform(dpr, 0, 0, dpr, 0, 0)
      g.fillStyle = ink('sea')
      g.fillRect(0, 0, size.w, size.h)
      g.lineJoin = g.lineCap = 'round'
      for (const turn of [-SIZE, 0, SIZE, 2 * SIZE]) {
        const left = size.w / 2 + (turn - v.x) * v.k
        if (left > size.w || left + SIZE * 1.1 * v.k < 0) continue
        g.setTransform(v.k * dpr, 0, 0, v.k * dpr, left * dpr, (size.h / 2 - v.y * v.k) * dpr)
        // Shallow water in three steps, as on a printed chart.
        g.strokeStyle = ink('shallow')
        for (const [wide, tone] of [[26, 0.35], [16, 0.5], [7, 1]]) {
          g.globalAlpha = tone
          g.lineWidth = wide / v.k
          g.stroke(world.all)
        }
        g.globalAlpha = 1
        g.strokeStyle = ink('coast')
        g.lineWidth = 1.6 / v.k
        g.stroke(world.all)
        g.fillStyle = ink('land')
        g.fill(world.all, 'evenodd')
        for (const { land } of scene.spots) {
          g.globalAlpha = part
          g.fillStyle = ink('there')
          g.fill(land.path, 'evenodd')
          g.globalAlpha = 1
        }
        g.strokeStyle = ink('line')
        g.lineWidth = 0.8 / v.k
        g.stroke(world.borders)
        // The user's own country stands out of the land.
        if (scene.here) {
          g.save()
          g.shadowColor = ink('shade')
          g.shadowBlur = 14 * dpr
          g.shadowOffsetY = 8 * dpr
          g.fillStyle = ink('side')
          g.fill(scene.here.path, 'evenodd')
          g.restore()
          for (let i = 0; i <= 5; i++) {
            g.save()
            g.translate(0, -i / v.k)
            g.fillStyle = ink(i === 5 ? 'home' : 'side')
            g.fill(scene.here.path, 'evenodd')
            g.restore()
          }
        }
      }
      g.setTransform(dpr, 0, 0, dpr, 0, 0)

      // Names of the largest countries that have room, whole or not at all.
      const settled = Math.max(0, part * 2.5 - 1.5)
      if (settled) {
        g.globalAlpha = settled
        g.font = `600 ${spaced ? 10 : 11}px ${getLang() === 'fa' ? css.fontFamily : css.getPropertyValue('--display')}`
        g.letterSpacing = spaced ? '0.08em' : '0px'
        g.textAlign = 'center'
        g.textBaseline = 'middle'
        g.fillStyle = ink('name')
        const taken = [...scene.taken]
        for (const { land } of scene.spots) {
          const a = scene.hereAt
          const b = place(land)
          if (!a) continue
          const c = bend(a, b)
          for (let i = 0; i <= 40; i++) {
            const q = i / 40
            const [x, y] = [0, 1].map((d) => a[d] * (1 - q) ** 2 + 2 * c[d] * q * (1 - q) + b[d] * q * q)
            taken.push([x - 4, y - 4, x + 4, y + 4])
          }
        }
        // Points are tested in the map's own units.
        g.setTransform(1, 0, 0, 1, 0, 0)
        const free = [...world.lands.values()].filter((l) => l !== scene.here && /[A-Z]{2}/.test(l.code) && l.w * v.k > 34).sort((a, b) => b.w * b.h - a.w * a.h)
        const names: [string, number, number][] = []
        for (const c of free) {
          const [x, y] = place(c)
          const name = (countryName(c.code) ?? '').toLocaleUpperCase(getLang())
          const w = g.measureText(name).width
          const r = [x - w / 2 - 5, y - 9, x + w / 2 + 5, y + 9] as const
          // A name keeps clear of the countries that stand out.
          const covers = [scene.here, ...scene.spots.map((s) => s.land)].some((l) => l && [-1, -0.5, 0, 0.5, 1].some((i) => [-8, 0, 8, 14].some((dy) => g.isPointInPath(l.path, l.x + wrapped(v.x + (x + i * (w / 2 + 6) - size.w / 2) / v.k - l.x), v.y + (y + dy - size.h / 2) / v.k, 'evenodd'))))
          if (covers || w > c.w * v.k * 0.92 || r[0] < 8 || r[1] < 8 || r[2] > size.w - 8 || r[3] > size.h - 8 || taken.some((q) => r[0] < q[2] && r[2] > q[0] && r[1] < q[3] && r[3] > q[1])) continue
          taken.push([...r])
          if (names.push([name, x, y]) === 14) break
        }
        g.setTransform(dpr, 0, 0, dpr, 0, 0)
        for (const [name, x, y] of names) g.fillText(name, x, y)
        g.globalAlpha = 1
      }

      const a = scene.here && place(scene.here)
      if (a)
        for (const { land } of scene.spots) {
          const b = place(land)
          const c = bend(a, b)
          g.beginPath()
          g.moveTo(...a)
          for (let i = 1; i <= 48; i++) {
            const q = (i / 48) * part
            g.lineTo(a[0] * (1 - q) ** 2 + 2 * c[0] * q * (1 - q) + b[0] * q * q, a[1] * (1 - q) ** 2 + 2 * c[1] * q * (1 - q) + b[1] * q * q)
          }
          g.strokeStyle = accent
          g.lineWidth = 2
          g.stroke()
        }
    }

    if (still || !moves) {
      from.current = goal
      draw(goal, 1)
      return
    }
    let frame = 0
    const began = performance.now()
    const step = (now: number) => {
      const p = Math.min(1, (now - began) / FLY)
      const q = ease(p)
      const v = { x: start.x + wrapped(goal.x - start.x) * q, y: start.y + (goal.y - start.y) * q, k: start.k * (goal.k / start.k) ** q }
      from.current = v
      draw(v, p)
      if (p < 1) frame = requestAnimationFrame(step)
      else from.current = goal
    }
    frame = requestAnimationFrame(step)
    return () => cancelAnimationFrame(frame)
  }, [world, scene, size, theme, lang, still, fonts])

  return (
    <div className="wmap" ref={box} aria-hidden>
      <canvas ref={canvas} />
      {scene && (
        <div className="wmap-pins" key={key || 'home'} dir="ltr">
          {scene.spots.map(({ land }) => {
            const p = [size.w / 2 + wrapped(land.x - scene.view.x) * scene.view.k, size.h / 2 + (land.y - scene.view.y) * scene.view.k]
            return <i key={land.code} className="wmap-dot" style={{ left: p[0], top: p[1] }} />
          })}
          {scene.pins.map((p) => (
            <span key={p.code} className={`wmap-pill${p.n > 1 ? " many" : ""}`} style={p.box}>
              <FlagIcon country={p.code} />
              {p.n > 1 && p.n}
            </span>
          ))}
          {scene.hereAt && (
            <>
              <span className="wmap-home" style={{ left: scene.hereAt[0], top: scene.hereAt[1] - 5 }}>
                <svg width="52" height="62" viewBox="0 0 52 62">
                  <path d="M26 60c-1.6 0-2.8-1.2-4-3-1.6-2.4-3-4.3-6.6-6A25 25 0 1 1 36.600 51c-3.600 1.700-5 3.600-6.600 6-1.200 1.800-2.400 3-4 3z" />
                </svg>
                <FlagIcon country={home} />
              </span>
            </>
          )}
        </div>
      )}
    </div>
  )
}
