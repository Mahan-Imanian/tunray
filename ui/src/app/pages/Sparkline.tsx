// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, useMemo, useState } from 'react'
import type { HealthPoint } from '../types'
import { fmtTime } from './common'
import { ms, t } from '../i18n'

const TOP = 18

/** A second line drawn over the first, without a fill, with its own colour token and name. */
type Second = { points: HealthPoint[]; tone: string; name: string }

/**
 * Delay checks by default. `format`, `floor`, `label` and `second` let it draw other series, such as live speeds,
 * where `ms` holds the value. The chart covers `span` milliseconds up to the last point, so a short session fills
 * only its own part, and `since` names the start.
 */
export function Sparkline({
  points,
  span,
  since,
  height = 84,
  format = ms,
  floor = 200,
  label,
  name,
  second,
}: {
  points: HealthPoint[]
  span: number
  since: string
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
  const max = Math.max(floor, ...ok.map((p) => p.ms), ...okSecond.map((p) => p.ms))
  const end = points[points.length - 1]?.at ?? 0
  const x = (at: number) => W - ((end - at) / span) * W
  // The strip on top holds the printed maximum.
  const y = (ms: number) => H - 4 - (ms / max) * (H - 4 - TOP)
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
    for (const p of points) {
      if (end - p.at > span) continue
      if (p.ms == null) flush()
      else run.push([x(p.at), y(p.ms)])
    }
    flush()
    return { line, area }
    // x and y only depend on these
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [points, max, H, span])
  const line2 = useMemo(() => {
    const pts = (second?.points ?? []).filter((p) => end - p.at <= span)
    return pts.map((p, i) => (p.ms == null ? '' : `${i && pts[i - 1].ms != null ? 'L' : 'M'}${x(p.at).toFixed(1)},${y(p.ms).toFixed(1)}`)).join('')
    // x and y only depend on these
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [second?.points, max, H, end, span])
  const h = hover != null ? points[hover] : null
  const h2 = hover != null ? second?.points[hover] : undefined

  return (
    <>
    <div className="spark" style={{ height }} dir="ltr">
      <span className="spark-max" aria-hidden>{format(max)}</span>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        role="img"
        aria-label={label ?? (ok.length ? t('Delay over the last {n} checks, latest {ms} ms', { n: points.length, ms: ok[ok.length - 1].ms }) : t('Delay over the last {n} checks', { n: points.length }))}
        onMouseMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect()
          const at = end - (1 - (e.clientX - r.left) / r.width) * span
          setHover(points.reduce((best, p, i) => (Math.abs(p.at - at) < Math.abs(points[best].at - at) ? i : best), 0))
        }}
        onMouseLeave={() => setHover(null)}
      >
        <defs>
          <linearGradient id={`g${id}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" style={{ stopColor: 'var(--accent-ink)', stopOpacity: 0.32 }} />
            <stop offset="100%" style={{ stopColor: 'var(--accent-ink)', stopOpacity: 0 }} />
          </linearGradient>
        </defs>
        <line x1="0" x2={W} y1={TOP} y2={TOP} style={{ stroke: 'var(--fg-08)' }} vectorEffect="non-scaling-stroke" />
        <path d={area} fill={`url(#g${id})`} />
        <path d={line} fill="none" style={{ stroke: 'var(--accent-ink)' }} strokeWidth="2" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />
        {second && <path d={line2} fill="none" style={{ stroke: `var(${second.tone})` }} strokeWidth="1.5" vectorEffect="non-scaling-stroke" strokeLinejoin="round" strokeLinecap="round" />}
        {h && <line x1={x(h.at)} x2={x(h.at)} y1="0" y2={H} style={{ stroke: 'var(--fg-20)' }} vectorEffect="non-scaling-stroke" />}
      </svg>
      {h && (
        <div className="spark-tip" style={{ left: `${(x(h.at) / W) * 100}%` }}>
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
    <div className="spark-x" dir="ltr" aria-hidden>
      <span dir="auto">{since}</span>
      <span dir="auto">{t('Now')}</span>
    </div>
    </>
  )
}
