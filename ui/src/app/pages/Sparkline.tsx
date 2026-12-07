// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, useMemo, useState } from 'react'
import type { HealthPoint } from '../types'
import { fmtTime } from './common'
import { ms, t } from '../i18n'

/** A second line drawn over the first, without a fill, with its own colour token and name. */
type Second = { points: HealthPoint[]; tone: string; name: string }

/**
 * Delay checks by default. `format`, `floor`, `label` and `second` let it draw other series, such as live speeds,
 * where `ms` holds the value.
 */
export function Sparkline({
  points,
  height = 84,
  format = ms,
  floor = 200,
  label,
  name,
  second,
}: {
  points: HealthPoint[]
  height?: number
  format?: (v: number) => string
  floor?: number
  label?: string
  name?: string
  second?: Second
}) {
  const id = useId()
  const [hover, setHover] = useState<number | null>(null)
  const W = 600
  const H = height
  const ok = points.filter((p) => p.ms != null) as { at: number; ms: number }[]
  const okSecond = (second?.points.filter((p) => p.ms != null) ?? []) as { at: number; ms: number }[]
  const max = Math.max(floor, ...ok.map((p) => p.ms), ...okSecond.map((p) => p.ms)) * 1.2
  const x = (i: number) => (points.length < 2 ? W : (i / (points.length - 1)) * W)
  const y = (ms: number) => H - 4 - (ms / max) * (H - 8)
  const { line, area } = useMemo(() => {
    let line = ''
    let area = ''
    let run: [number, number][] = []
    const flush = () => {
      if (!run.length) return
      line += run.map(([px, py], i) => `${i ? 'L' : 'M'}${px.toFixed(1)},${py.toFixed(1)}`).join('')
      area += `M${run[0][0].toFixed(1)},${H}` + run.map(([px, py]) => `L${px.toFixed(1)},${py.toFixed(1)}`).join('') + `L${run[run.length - 1][0].toFixed(1)},${H}Z`
      run = []
    }
    points.forEach((p, i) => (p.ms == null ? flush() : run.push([x(i), y(p.ms)])))
    flush()
    return { line, area }
    // x and y only depend on points and max, which are covered here
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [points, max, H])
  const line2 = useMemo(() => {
    const pts = second?.points ?? []
    const x2 = (i: number) => (pts.length < 2 ? W : (i / (pts.length - 1)) * W)
    return pts.map((p, i) => (p.ms == null ? '' : `${i && pts[i - 1].ms != null ? 'L' : 'M'}${x2(i).toFixed(1)},${y(p.ms).toFixed(1)}`)).join('')
    // y only depends on max and H, which are covered here
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [second?.points, max, H])
  const h = hover != null ? points[hover] : null
  const h2 = hover != null ? second?.points[hover] : undefined

  return (
    <div className="spark" style={{ height }}>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label ?? (ok.length ? t('Delay over the last {n} checks, latest {ms} ms', { n: points.length, ms: ok[ok.length - 1].ms }) : t('Delay over the last {n} checks', { n: points.length }))}
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect()
          setHover(Math.round(((e.clientX - r.left) / r.width) * (points.length - 1)))
        }}
        onMouseLeave={() => setHover(null)}
      >
        <defs>
          <linearGradient id={`g${id}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" style={{ stopColor: 'var(--accent-ink)', stopOpacity: 0.32 }} />
            <stop offset="100%" style={{ stopColor: 'var(--accent-ink)', stopOpacity: 0 }} />
          </linearGradient>
        </defs>
        <path d={area} fill={`url(#g${id})`} />
        <path d={line} fill="none" style={{ stroke: 'var(--accent-ink)' }} strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />
        {second && <path d={line2} fill="none" style={{ stroke: `var(${second.tone})` }} strokeWidth="1.5" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />}
        {hover != null && <line x1={x(hover)} x2={x(hover)} y1="0" y2={H} style={{ stroke: 'var(--fg-20)' }} vectorEffect="non-scaling-stroke" />}
      </svg>
      {h && (
        <div className="spark-tip" style={{ left: `${(x(hover!) / W) * 100}%` }}>
          <b>
            {name && `${name} `}
            {h.ms == null ? t('Missed') : format(h.ms)}
          </b>
          {second && h2 && h2.ms != null && (
            <b style={{ color: `var(${second.tone})` }}>
              {second.name} {format(h2.ms)}
            </b>
          )}
          <span>{fmtTime(h.at)}</span>
        </div>
      )}
    </div>
  )
}
