// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useState } from 'react'
import { Area, AreaChart, CartesianGrid, XAxis, YAxis } from 'recharts'
import { Check, CircleAlert, Copy, Loader2, Play, Power, QrCode, RefreshCw } from 'lucide-react'
import { toast } from 'sonner'
import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert'
import { Button } from '@/components/ui/button'
import { ChartContainer, ChartTooltip, ChartTooltipContent, type ChartConfig } from '@/components/ui/chart'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Result } from './ServerTable'
import { delayTone, type Server } from '@/data'
import type { ConnState } from '@/components/connection'
import { cn } from '@/lib/utils'

const tone = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-muted-foreground' }
const chart = { delay: { label: 'Delay', color: 'var(--protected)' } } satisfies ChartConfig

function history(sv: Server) {
  const base = sv.real ?? sv.ping ?? 120
  return Array.from({ length: 24 }, (_, i) => {
    const fail = sv.result === 'failed' && i > 16
    const wobble = Math.sin(i * 1.7 + base) * 0.12 + Math.sin(i * 0.6) * 0.08
    return { t: `${24 - i}m`, delay: fail ? null : Math.round(base * (1 + wobble)) }
  })
}

function Field({ k, v, mono = true }: { k: string; v: string; mono?: boolean }) {
  const [done, setDone] = useState(false)
  return (
    <div className="group flex h-8 items-center gap-3 text-[13px]">
      <span className="w-24 shrink-0 text-muted-foreground">{k}</span>
      <span className={cn('min-w-0 flex-1 truncate', mono && 'font-mono text-[12.5px]')}>{v}</span>
      {v !== '—' && (
        <button
          type="button"
          aria-label={`Copy ${k}`}
          onClick={() => {
            navigator.clipboard?.writeText(v).catch(() => undefined)
            setDone(true)
            setTimeout(() => setDone(false), 1200)
          }}
          className="grid size-6 cursor-pointer place-items-center rounded-md text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 hover:bg-muted hover:text-foreground focus-visible:opacity-100"
        >
          {done ? <Check className="size-3.5 text-[var(--ok)]" /> : <Copy className="size-3.5" />}
        </button>
      )}
    </div>
  )
}

function Metric({ label, value, unit, cls }: { label: string; value: string; unit?: string; cls?: string }) {
  return (
    <div className="flex flex-col gap-0.5 px-4 first:pl-0">
      <span className="text-[11px] font-medium text-muted-foreground">{label}</span>
      <span className={cn('num font-heading text-xl font-semibold tracking-tight', cls)}>
        {value}
        {unit && <span className="ml-0.5 text-xs font-medium text-muted-foreground">{unit}</span>}
      </span>
    </div>
  )
}

type Props = {
  server: Server | undefined
  conn: ConnState
  connectedId: string | null
  testing: boolean
  onTest: () => void
  onConnect: () => void
  onCopy: () => void
  onQr: () => void
  onUpdate: () => void
}

export function Inspector({ server: sv, conn, connectedId, testing, onTest, onConnect, onCopy, onQr, onUpdate }: Props) {
  const data = useMemo(() => (sv ? history(sv) : []), [sv])
  if (!sv) return <div className="grid h-full place-items-center text-sm text-muted-foreground">Select a server to see its details.</div>

  const live = connectedId === sv.id && conn === 'on'
  const ok = data.filter((d) => d.delay != null).length
  const uptime = Math.round((ok / data.length) * 100)

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="min-h-0 flex-1 overflow-auto">
        <div className="flex flex-col gap-3 border-b p-4">
          <div className="flex items-start gap-3">
            <span className={cn('num grid size-9 shrink-0 place-items-center rounded-lg text-xs font-bold', live ? 'bg-[var(--protected)] text-black' : 'bg-muted text-muted-foreground')}>{sv.code}</span>
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <h2 className="truncate font-heading text-lg font-semibold tracking-tight">{sv.name}</h2>
                {live && <span className="rounded bg-[var(--protected)]/15 px-1.5 text-[11px] leading-5 font-medium text-[var(--protected)]">Live</span>}
              </div>
              <p className="truncate text-xs text-muted-foreground">
                {sv.city}, {sv.country} · {sv.group}
              </p>
            </div>
            <Result sv={sv} busy={testing} />
          </div>

          <div className="flex divide-x">
            <Metric label="Delay" value={sv.real == null ? '—' : String(sv.real)} unit={sv.real == null ? undefined : 'ms'} cls={tone[delayTone(sv.real)]} />
            <Metric label="Ping" value={sv.ping == null ? '—' : String(sv.ping)} unit={sv.ping == null ? undefined : 'ms'} />
            <Metric label="Speed" value={sv.speed == null ? '—' : String(sv.speed)} unit={sv.speed == null ? undefined : 'MB/s'} />
            <Metric label="Uptime" value={`${uptime}`} unit="%" />
          </div>
        </div>

        {sv.result === 'failed' && sv.reason && !testing && (
          <div className="border-b p-4">
            <Alert variant="destructive">
              <CircleAlert />
              <AlertTitle>{sv.reason.split(':')[0]}</AlertTitle>
              <AlertDescription>
                <p>{sv.reason.includes(':') ? sv.reason.split(':').slice(1).join(':').trim() : 'The last test did not get through.'}.</p>
                <div className="mt-2 flex gap-2">
                  <Button size="xs" variant="outline" onClick={onUpdate}>
                    <RefreshCw />
                    Update subscription
                  </Button>
                  <Button size="xs" variant="ghost" onClick={onTest}>
                    Test again
                  </Button>
                </div>
              </AlertDescription>
            </Alert>
          </div>
        )}

        <div className="border-b px-4 pt-3 pb-1">
          <div className="flex items-baseline justify-between">
            <span className="text-xs font-medium">Delay history</span>
            <span className="text-[11px] text-muted-foreground">Last 24 minutes</span>
          </div>
          <ChartContainer config={chart} className="aspect-auto h-28 w-full">
            <AreaChart data={data} margin={{ top: 8, right: 4, left: -24, bottom: 0 }}>
              <defs>
                <linearGradient id="insp-fill" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="var(--color-delay)" stopOpacity={0.35} />
                  <stop offset="100%" stopColor="var(--color-delay)" stopOpacity={0} />
                </linearGradient>
              </defs>
              <CartesianGrid vertical={false} strokeDasharray="3 3" />
              <XAxis dataKey="t" tickLine={false} axisLine={false} interval={7} tick={{ fontSize: 10 }} />
              <YAxis tickLine={false} axisLine={false} width={44} tick={{ fontSize: 10 }} />
              <ChartTooltip cursor={false} content={<ChartTooltipContent indicator="line" />} />
              <Area dataKey="delay" type="monotone" stroke="var(--color-delay)" strokeWidth={1.5} fill="url(#insp-fill)" connectNulls={false} isAnimationActive={false} />
            </AreaChart>
          </ChartContainer>
        </div>

        <div className="px-4 py-3">
          <span className="text-xs font-medium">Connection</span>
          <Field k="Protocol" v={sv.protocol} mono={false} />
          <Field k="Address" v={`${sv.city.toLowerCase().replace(/\s/g, '')}.example:${sv.port}`} />
          <Field k="Transport" v={sv.transport} mono={false} />
          {sv.flow && <Field k="Flow" v={sv.flow} />}
          <span className="mt-3 block text-xs font-medium">{sv.security === 'REALITY' ? 'REALITY' : 'Security'}</span>
          <Field k="Security" v={sv.security} mono={false} />
          <Field k="SNI" v={sv.sni} />
          <Field k="Fingerprint" v={sv.fingerprint} />
        </div>
      </div>

      <div className="flex shrink-0 items-center gap-1.5 border-t p-3">
        <Tooltip>
          <TooltipTrigger render={<Button variant="outline" size="icon-sm" onClick={onTest} disabled={testing} aria-label="Test this server" />}>
            {testing ? <Loader2 className="animate-spin" /> : <Play />}
          </TooltipTrigger>
          <TooltipContent>Test delay</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger render={<Button variant="outline" size="icon-sm" onClick={() => { onCopy(); toast.success('Share link copied') }} aria-label="Copy share link" />}>
            <Copy />
          </TooltipTrigger>
          <TooltipContent>Copy share link</TooltipContent>
        </Tooltip>
        <Tooltip>
          <TooltipTrigger render={<Button variant="outline" size="icon-sm" onClick={onQr} aria-label="Show QR code" />}>
            <QrCode />
          </TooltipTrigger>
          <TooltipContent>Show QR code</TooltipContent>
        </Tooltip>
        <Button onClick={onConnect} variant={live ? 'outline' : 'default'} className={cn('ml-auto min-w-32', !live && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')}>
          <Power />
          {live ? 'Disconnect' : 'Connect'}
        </Button>
      </div>
    </div>
  )
}
