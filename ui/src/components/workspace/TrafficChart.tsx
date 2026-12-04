// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from 'recharts'
import { ChartContainer, ChartLegend, ChartLegendContent, ChartTooltip, ChartTooltipContent, type ChartConfig } from '@/components/ui/chart'

const config = {
  down: { label: 'Download', color: 'var(--protected)' },
  up: { label: 'Upload', color: 'var(--chart-2)' },
} satisfies ChartConfig

type Point = { t: string; down: number; up: number }

function seed(): Point[] {
  return Array.from({ length: 60 }, (_, i) => ({
    t: `${60 - i}s`,
    down: Math.round((1.6 + Math.sin(i / 6) * 0.9 + Math.abs(Math.sin(i * 12.9)) * 0.6) * 100) / 100,
    up: Math.round((0.15 + Math.abs(Math.sin(i / 4)) * 0.12) * 100) / 100,
  }))
}

function Stat({ label, value, unit, color }: { label: string; value: string; unit: string; color?: string }) {
  return (
    <div className="flex flex-col">
      <span className="flex items-center gap-1.5 text-[11px] font-medium text-muted-foreground">
        {color && <span className="size-2 rounded-[2px]" style={{ background: color }} />}
        {label}
      </span>
      <span className="num font-heading text-lg font-semibold tracking-tight">
        {value}
        <span className="ml-0.5 text-xs font-medium text-muted-foreground">{unit}</span>
      </span>
    </div>
  )
}

export function TrafficChart({ active }: { active: boolean }) {
  const [data, setData] = useState<Point[]>(seed)

  useEffect(() => {
    if (!active) return
    const id = setInterval(() => {
      if (document.hidden) return
      setData((d) => {
        const last = d[d.length - 1]
        const down = Math.max(0.1, Math.round((last.down + (Math.random() - 0.5) * 0.8) * 100) / 100)
        const up = Math.max(0.02, Math.round((last.up + (Math.random() - 0.5) * 0.08) * 100) / 100)
        return [...d.slice(1), { t: '', down, up }].map((p, i, arr) => ({ ...p, t: `${arr.length - i}s` }))
      })
    }, 1000)
    return () => clearInterval(id)
  }, [active])

  const now = data[data.length - 1]
  const peak = Math.max(...data.map((d) => d.down))
  const total = data.reduce((s, d) => s + d.down + d.up, 0)

  return (
    <div className="flex h-full min-h-0 gap-6 px-4 py-3">
      <div className="grid w-56 shrink-0 grid-cols-2 content-center gap-x-4 gap-y-3">
        <Stat label="Download" value={active ? now.down.toFixed(1) : '0'} unit="MB/s" color="var(--protected)" />
        <Stat label="Upload" value={active ? String(Math.round(now.up * 1000)) : '0'} unit="KB/s" color="var(--chart-2)" />
        <Stat label="Peak" value={peak.toFixed(1)} unit="MB/s" />
        <Stat label="Last minute" value={total.toFixed(0)} unit="MB" />
      </div>
      <ChartContainer config={config} className="aspect-auto h-full min-h-0 w-full min-w-0">
        <AreaChart data={data} margin={{ top: 6, right: 8, left: -12, bottom: 0 }}>
          <defs>
            <linearGradient id="t-down" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--color-down)" stopOpacity={0.35} />
              <stop offset="100%" stopColor="var(--color-down)" stopOpacity={0} />
            </linearGradient>
            <linearGradient id="t-up" x1="0" y1="0" x2="0" y2="1">
              <stop offset="0%" stopColor="var(--color-up)" stopOpacity={0.3} />
              <stop offset="100%" stopColor="var(--color-up)" stopOpacity={0} />
            </linearGradient>
          </defs>
          <CartesianGrid vertical={false} strokeDasharray="3 3" />
          <XAxis dataKey="t" tickLine={false} axisLine={false} interval={9} tick={{ fontSize: 10 }} />
          <YAxis tickLine={false} axisLine={false} width={40} tick={{ fontSize: 10 }} unit=" MB" />
          <ChartTooltip cursor={{ strokeDasharray: '3 3' }} content={<ChartTooltipContent indicator="line" />} />
          <ChartLegend verticalAlign="top" align="right" content={<ChartLegendContent />} />
          <Area dataKey="down" type="monotone" stroke="var(--color-down)" strokeWidth={1.5} fill="url(#t-down)" isAnimationActive={false} />
          <Area dataKey="up" type="monotone" stroke="var(--color-up)" strokeWidth={1.5} fill="url(#t-up)" isAnimationActive={false} />
        </AreaChart>
      </ChartContainer>
    </div>
  )
}
