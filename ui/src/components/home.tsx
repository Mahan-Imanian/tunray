// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useRef, useState } from 'react'
import NumberFlow from '@number-flow/react'
import { ArrowDown, ArrowUp, Check, TriangleAlert } from 'lucide-react'
import { PolarAngleAxis, RadialBar, RadialBarChart } from 'recharts'
import { Badge } from '@/components/ui/badge'
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { ChartContainer, type ChartConfig } from '@/components/ui/chart'
import type { ConnState } from './connection'

export function StatCard({ label, value, suffix, badge, badgeIcon, foot, sub, decimals = 0 }: { label: string; value: number | null; suffix?: string; badge: string; badgeIcon: React.ReactNode; foot: string; sub: string; decimals?: number }) {
  return (
    <Card className="h-full gap-2 bg-gradient-to-t from-primary/[0.03] to-card py-4">
      <CardHeader>
        <CardDescription>{label}</CardDescription>
        <CardTitle className="num font-heading text-2xl font-semibold tracking-tight">
          {value == null ? '—' : <NumberFlow value={value} suffix={suffix} format={{ maximumFractionDigits: decimals, minimumFractionDigits: decimals }} />}
        </CardTitle>
        <CardAction>
          <Badge variant="outline" className="gap-1">
            {badgeIcon}
            {badge}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardFooter className="mt-auto flex-col items-start gap-0.5 text-sm">
        <span className="font-medium">{foot}</span>
        <span className="text-muted-foreground">{sub}</span>
      </CardFooter>
    </Card>
  )
}

const healthChart = { score: { label: 'Health', color: 'var(--protected)' } } satisfies ChartConfig

export function HealthCard({ state }: { state: ConnState }) {
  const on = state === 'on'
  const score = on ? 96 : state === 'connecting' ? 35 : 0
  const checks = [
    ['DNS leaks', on ? 'None found' : 'Not checked', on],
    ['IPv6 traffic', on ? 'Blocked' : 'Exposed', on],
    ['Sites reachable', on ? '4 of 4' : '—', on],
    ['Kill switch', 'Armed', true],
  ] as const
  return (
    <Card className="h-full gap-2">
      <CardHeader>
        <CardTitle>Health</CardTitle>
        <CardDescription>{on ? 'Checked 8 seconds ago' : 'Connect to run checks'}</CardDescription>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col">
        <div className="relative mx-auto aspect-square w-full max-w-[136px]">
          <ChartContainer config={healthChart} className="aspect-square w-full">
            <RadialBarChart data={[{ name: 'score', score, fill: 'var(--color-score)' }]} startAngle={90} endAngle={-270} innerRadius="78%" outerRadius="100%">
              <PolarAngleAxis type="number" domain={[0, 100]} tick={false} />
              <RadialBar dataKey="score" background={{ fill: 'var(--muted)' }} cornerRadius={20} isAnimationActive={false} />
            </RadialBarChart>
          </ChartContainer>
          <div className="absolute inset-0 grid place-items-center">
            <div className="flex flex-col items-center">
              <span className="num font-heading text-3xl font-semibold tracking-tight">{on ? <NumberFlow value={score} /> : '–'}</span>
              <span className="text-xs text-muted-foreground">{on ? 'Excellent' : 'No data'}</span>
            </div>
          </div>
        </div>
        <div className="mt-2 flex flex-col divide-y">
          {checks.map(([label, value, ok]) => (
            <div key={label} className="flex h-8 items-center justify-between text-sm">
              <span className="text-muted-foreground">{label}</span>
              <span className="flex items-center gap-1.5 font-medium">
                {ok ? <Check className="size-3.5 text-[var(--ok)]" /> : <TriangleAlert className="size-3.5 text-[var(--warn)]" />}
                {value}
              </span>
            </div>
          ))}
        </div>
      </CardContent>
    </Card>
  )
}

export function TrafficCard({ active }: { active: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [now, setNow] = useState({ down: 3.1, up: 210 })
  const series = useRef<number[]>(Array.from({ length: 90 }, (_, i) => 1.5 + Math.sin(i / 6) * 0.8 + Math.abs(Math.sin(i * 12.9898)) * 0.5))

  useEffect(() => {
    const draw = () => {
      const c = canvas.current
      if (!c) return
      const dpr = Math.min(window.devicePixelRatio || 1, 2)
      const w = c.clientWidth
      const h = c.clientHeight
      c.width = w * dpr
      c.height = h * dpr
      const ctx = c.getContext('2d')!
      ctx.scale(dpr, dpr)
      const line = getComputedStyle(document.documentElement).getPropertyValue('--protected').trim()
      const s = series.current
      const max = Math.max(...s) * 1.2
      const pts = s.map((v, i) => [(i / (s.length - 1)) * w, h - (v / max) * h] as const)
      const grad = ctx.createLinearGradient(0, 0, 0, h)
      grad.addColorStop(0, `color-mix(in oklab, ${line} 30%, transparent)`)
      grad.addColorStop(1, `color-mix(in oklab, ${line} 0%, transparent)`)
      ctx.beginPath()
      pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)))
      ctx.lineTo(w, h)
      ctx.lineTo(0, h)
      ctx.closePath()
      ctx.fillStyle = grad
      ctx.fill()
      ctx.beginPath()
      pts.forEach(([x, y], i) => (i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)))
      ctx.strokeStyle = line
      ctx.lineWidth = 1.5
      ctx.stroke()
    }
    draw()
    const ro = new ResizeObserver(draw)
    if (canvas.current) ro.observe(canvas.current)
    const mo = new MutationObserver(draw)
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'class'] })
    const id = window.setInterval(() => {
      if (document.hidden || !active) return
      const next = Math.max(0.2, series.current[series.current.length - 1] + (Math.random() - 0.5) * 0.8)
      series.current = [...series.current.slice(1), next]
      setNow({ down: Math.round(next * 10) / 10, up: Math.round(next * 70) })
      draw()
    }, 1000)
    return () => {
      clearInterval(id)
      ro.disconnect()
      mo.disconnect()
    }
  }, [active])

  return (
    <Card className="h-full gap-2">
      <CardHeader>
        <CardTitle>Traffic</CardTitle>
        <CardDescription>Last 90 seconds</CardDescription>
        <CardAction className="flex gap-4 text-sm">
          <span className="flex items-center gap-1 text-muted-foreground">
            <ArrowDown className="size-3.5" />
            <span className="num font-mono text-foreground">{active ? <NumberFlow value={now.down} suffix=" MB/s" format={{ minimumFractionDigits: 1, maximumFractionDigits: 1 }} /> : '0 KB/s'}</span>
          </span>
          <span className="flex items-center gap-1 text-muted-foreground">
            <ArrowUp className="size-3.5" />
            <span className="num font-mono text-foreground">{active ? <NumberFlow value={now.up} suffix=" KB/s" /> : '0 KB/s'}</span>
          </span>
        </CardAction>
      </CardHeader>
      <CardContent className="min-h-0 flex-1">
        <canvas ref={canvas} className="size-full" aria-hidden />
      </CardContent>
    </Card>
  )
}

