// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useLayoutEffect, useRef, useState } from 'react'
import { Check, Cloud, Monitor } from 'lucide-react'
import { getLang, t } from './i18n'
import type { WarpLaneId, WarpScan } from './types'
import { scanRunning } from './warpScan'

const LANES: WarpLaneId[] = ['wireguard', 'http2', 'http3']
/** The height while looking, and once it's done and the servers need the room. */
const TALL = 124
const LOW = 76
/** Where each kind meets the network, from top to bottom, and how far its lines spread around that. */
const BAND = [26, 62, 98]
const SPREAD = 15
/** Lines that move while answers are awaited, by kind and by place in its band. */
const PROBES = LANES.flatMap((_, k) => [-0.9, 0.1, 0.8].map((at) => ({ k, at })))

/** Spreads a kind's tries evenly over its band, however many come. */
const place = (k: number, i: number) => BAND[k] + (((i + 1) * 0.618034) % 1) * 2 * SPREAD - SPREAD

/**
 * What the setup is doing, drawn from its real results: every try leaves this PC, stops at the network or gets through
 * to Cloudflare, and the ones that got through are checked and sent data.
 */
export function WarpPaths({ scan }: { scan: WarpScan | null }) {
  const box = useRef<HTMLDivElement>(null)
  const [w, setW] = useState(460)
  useLayoutEffect(() => {
    const el = box.current
    if (!el) return
    const read = () => setW(Math.max(200, el.clientWidth))
    read()
    const ro = new ResizeObserver(read)
    ro.observe(el)
    return () => ro.disconnect()
  }, [])
  const [from, wall, to] = [46, Math.round(w * 0.54), w - 46]
  const stage = scan?.stage ?? 'idle'
  const h = stage === 'done' ? LOW : TALL
  const mid = h / 2
  const out = (y: number) => `M${from} ${mid}C${from + (wall - from) * 0.45} ${mid} ${wall - (wall - from) * 0.45} ${y} ${wall} ${y}`
  const through = (y: number) => `${out(y)}C${wall + (to - wall) * 0.45} ${y} ${to - (to - wall) * 0.45} ${mid} ${to} ${mid}`

  const lanes = LANES.map((id) => scan?.lanes.find((l) => l.lane === id)?.tries ?? [])
  const done = stage === 'done' ? LANES.flatMap((id, k) => (scan!.found.some((f) => f.lane === id) ? [k] : [])) : null
  const hits = done ? done.map((k) => ({ key: `d${k}`, y: (BAND[k] * h) / TALL })) : lanes.flatMap((tries, k) => tries.flatMap((ok, i) => (ok ? [{ key: `${k}.${i}`, y: place(k, i) }] : [])))
  const misses = done ? [] : lanes.flatMap((tries, k) => tries.flatMap((ok, i) => (ok ? [] : [{ key: `${k}.${i}`, y: place(k, i) }])))

  return (
    <div ref={box} className="warp-paths" data-stage={stage} aria-hidden>
      <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} style={getLang() === 'fa' ? { transform: 'scaleX(-1)' } : undefined}>
        <line className="wp-wall" x1={wall} x2={wall} y1={6} y2={h - 6} />
        {PROBES.map(({ k, at }, i) => (
          <path key={i} className="wp-way" d={out(BAND[k] + at * SPREAD)} />
        ))}
        {stage === 'keys' && <path className="wp-run wp-keys" pathLength={1} d={through(mid)} />}
        {stage === 'search' && PROBES.map(({ k, at }, i) => <path key={i} className="wp-run" pathLength={1} d={out(BAND[k] + at * SPREAD)} style={{ animationDelay: `${-((i * 0.37) % 1.5)}s` }} />)}
        {misses.map((m) => (
          <circle key={m.key} className="wp-miss" cx={wall} cy={m.y} r={2} />
        ))}
        {hits.map((h) => (
          <path key={h.key} className="wp-hit" pathLength={1} d={through(h.y)} />
        ))}
        {(stage === 'confirm' || stage === 'upload') && hits.map((h, i) => <path key={h.key} className="wp-run wp-data" pathLength={1} d={through(h.y)} style={{ animationDelay: `${-((i * 0.29) % 1.2)}s` }} />)}
      </svg>
      <span className="wp-end">
        <Monitor size={17} />
      </span>
      <span className={`wp-end wp-far${hits.length ? ' lit' : ''}`}>{done ? <Check size={17} strokeWidth={2.4} /> : <Cloud size={17} />}</span>
      <span className="wp-names">
        <small>{t('This PC')}</small>
        <small style={{ insetInlineStart: wall }}>{t('Your network')}</small>
        <small>Cloudflare</small>
      </span>
    </div>
  )
}

/** How each kind is doing: its name and how many of its tries got through. */
export function WarpKinds({ scan, names }: { scan: WarpScan | null; names: { id: WarpLaneId; name: string; what: () => string }[] }) {
  return (
    <ul className="warp-kinds">
      {names.map((l) => {
        const tries = scan?.lanes.find((x) => x.lane === l.id)?.tries ?? []
        const ok = tries.filter(Boolean).length
        return (
          <li key={l.id} className={ok ? 'hit' : undefined}>
            <b>{l.what()}</b>
            <small>{l.name}</small>
            {scan && <span>{tries.length ? t('{ok} of {n} work', { ok, n: tries.length }) : scanRunning(scan) ? t('Waiting') : ''}</span>}
          </li>
        )
      })}
    </ul>
  )
}
