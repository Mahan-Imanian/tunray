import { useMemo } from 'react'
import { geoInterpolate, geoNaturalEarth1 } from 'd3-geo'
import { motion, useReducedMotion } from 'motion/react'
import dots from '@/assets/land-dots.json'
import type { Server } from '@/data'

export const CITY: Record<string, [number, number]> = {
  Frankfurt: [8.68, 50.11],
  Amsterdam: [4.9, 52.37],
  'My VPS': [4.48, 51.92],
  Helsinki: [24.94, 60.17],
  Istanbul: [28.98, 41.01],
  'New York': [-74.0, 40.71],
}

export const YOU: [number, number] = [31.24, 30.04]

const W = 960
const H = 420

type Props = { server: Server; fallbacks: Server[]; state: 'off' | 'connecting' | 'on' }

export function RouteMap({ server, fallbacks, state }: Props) {
  const reduce = useReducedMotion()
  const projection = useMemo(() => geoNaturalEarth1().center([0, 44]).rotate([-22, 0]).scale(470).translate([W * 0.64, H * 0.5]), [])

  const grid = useMemo(
    () => (dots as [number, number][]).map((d) => projection(d)).filter((p): p is [number, number] => !!p && p[0] > -6 && p[0] < W + 6 && p[1] > -6 && p[1] < H + 6),
    [projection],
  )

  const from = projection(YOU)!
  const toLL = CITY[server.city] ?? CITY.Frankfurt
  const to = projection(toLL)!

  const arc = useMemo(() => {
    const interp = geoInterpolate(YOU, toLL)
    const pts = Array.from({ length: 48 }, (_, i) => projection(interp(i / 47))!)
    const lift = (i: number) => Math.sin((i / 47) * Math.PI) * 60
    return 'M' + pts.map((p, i) => `${p[0].toFixed(1)},${(p[1] - lift(i)).toFixed(1)}`).join('L')
  }, [projection, toLL])

  const live = state === 'on'
  const busy = state === 'connecting'

  return (
    <svg viewBox={`0 0 ${W} ${H}`} className="h-full w-full" preserveAspectRatio="xMidYMid slice" aria-hidden>
      <defs>
        <linearGradient id="route" x1="0" x2="1">
          <stop offset="0" stopColor="var(--accent-a)" stopOpacity="0.15" />
          <stop offset="1" stopColor="var(--accent-a)" stopOpacity="1" />
        </linearGradient>
        <radialGradient id="fade" cx="0.45" cy="0.55" r="0.75">
          <stop offset="0.55" stopColor="black" stopOpacity="0" />
          <stop offset="1" stopColor="black" stopOpacity="1" />
        </radialGradient>
        <mask id="vignette">
          <rect width={W} height={H} fill="white" />
          <rect width={W} height={H} fill="url(#fade)" />
        </mask>
      </defs>
      <g mask="url(#vignette)">
        {grid.map(([x, y], i) => (
          <circle key={i} cx={x} cy={y} r={1.35} fill="var(--map-dot)" />
        ))}
      </g>

      {fallbacks.map((s) => {
        const p = projection(CITY[s.city] ?? CITY.Frankfurt)!
        return <circle key={s.id} cx={p[0]} cy={p[1]} r={3} fill="var(--map-pin-idle)" />
      })}

      {(live || busy) && (
        <motion.path
          key={server.id}
          d={arc}
          fill="none"
          stroke="url(#route)"
          strokeWidth={2}
          strokeLinecap="round"
          initial={{ pathLength: 0, opacity: 0.4 }}
          animate={busy && !reduce ? { pathLength: [0, 1], opacity: [0.4, 1] } : { pathLength: 1, opacity: 1 }}
          transition={busy && !reduce ? { duration: 1.1, ease: [0.65, 0, 0.35, 1], repeat: Infinity, repeatDelay: 0.15 } : { duration: reduce ? 0 : 0.7, ease: [0.22, 1, 0.36, 1] }}
        />
      )}

      {live && !reduce && (
        <circle r={2.6} fill="var(--accent-a)">
          <animateMotion dur="2.4s" repeatCount="indefinite" path={arc} keyPoints="0;1" keyTimes="0;1" calcMode="spline" keySplines="0.45 0 0.55 1" />
        </circle>
      )}

      <g>
        <circle cx={from[0]} cy={from[1]} r={4.5} fill="var(--map-you)" stroke="var(--surface-1)" strokeWidth={2} />
        <text x={from[0] + 10} y={from[1] + 4} className="fill-[var(--text-2)] text-[12px] font-medium">You</text>
      </g>
      <g>
        <motion.circle
          key={server.id + '-pin'}
          cx={to[0]}
          cy={to[1]}
          r={5.5}
          fill={live ? 'var(--accent-a)' : 'var(--map-pin-idle)'}
          stroke="var(--surface-1)"
          strokeWidth={2}
          initial={{ scale: reduce ? 1 : 0.4 }}
          animate={{ scale: 1 }}
          transition={{ type: 'spring', stiffness: 420, damping: 24 }}
          style={{ transformOrigin: `${to[0]}px ${to[1]}px` }}
        />
        <text x={to[0] + 11} y={to[1] - 8} className="fill-[var(--text-1)] text-[12.5px] font-semibold">{server.city}</text>
      </g>
    </svg>
  )
}
