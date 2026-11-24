import { useEffect, useRef, useState } from 'react'
import NumberFlow from '@number-flow/react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { Activity, ArrowDown, ArrowUp, Check, Gauge, Power, RefreshCw, ShieldCheck, TriangleAlert, Wifi } from 'lucide-react'
import { PolarAngleAxis, RadialBar, RadialBarChart } from 'recharts'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Card, CardAction, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { ChartContainer, type ChartConfig } from '@/components/ui/chart'
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table'
import { Tabs, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { ConnectionGlobe } from './ConnectionGlobe'
import { SERVERS, YOU, delayTone, type Server } from '@/data'
import { cn } from '@/lib/utils'

export type ConnState = 'off' | 'connecting' | 'on'

const tone = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-muted-foreground' }

export function Delay({ ms }: { ms: number | null }) {
  return <span className={cn('num font-mono text-[13px]', tone[delayTone(ms)])}>{ms == null ? 'timeout' : `${ms} ms`}</span>
}

function useSeconds(running: boolean) {
  const [s, setS] = useState(0)
  useEffect(() => {
    if (!running) return
    const id = setInterval(() => setS((v) => v + 1), 1000)
    return () => {
      clearInterval(id)
      setS(0)
    }
  }, [running])
  return s
}

export function HeroCard({ state, server, onToggle, dark, accent }: { state: ConnState; server: Server; onToggle: () => void; dark: boolean; accent: readonly number[] }) {
  const on = state === 'on'
  const busy = state === 'connecting'
  const secs = useSeconds(on)
  const reduce = useReducedMotion()
  const [capture, setCapture] = useState('all')
  const others = SERVERS.filter((s) => s.id !== server.id).map((s) => s.loc)

  return (
    <Card className="relative h-full gap-0 overflow-hidden py-0">
      <div className="pointer-events-none absolute -top-[18%] -right-[12%] h-[136%] aspect-square">
        <ConnectionGlobe target={server.loc} you={YOU} others={others} active={on} dark={dark} accent={accent} />
      </div>
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-r from-card via-card/85 to-transparent" />
      <div className="relative flex h-full flex-col justify-between p-6">
        <div className="flex flex-col gap-2">
          <Badge variant="outline" className={cn('w-fit gap-1.5', on && 'border-[var(--protected)]/40 text-[var(--protected)]')}>
            {on ? <ShieldCheck /> : busy ? <Activity /> : <TriangleAlert />}
            {on ? 'Protected' : busy ? 'Connecting' : 'Not protected'}
          </Badge>
          <AnimatePresence mode="wait" initial={false}>
            <motion.h2
              key={state + server.id}
              initial={{ opacity: 0, filter: reduce ? 'none' : 'blur(4px)' }}
              animate={{ opacity: 1, filter: 'blur(0px)' }}
              exit={{ opacity: 0 }}
              transition={{ duration: 0.25 }}
              className="font-heading text-3xl font-semibold tracking-tight"
            >
              {on ? server.country : busy ? `Reaching ${server.city}` : 'Not connected'}
            </motion.h2>
          </AnimatePresence>
          <p className="text-sm text-muted-foreground">
            {on || busy ? `${server.city} · ${server.name} · ${server.protocol} ${server.transport}` : 'Connect picks the fastest working server and falls back on its own.'}
          </p>
        </div>

        <div className="flex flex-col gap-5">
          <div className="flex gap-8">
            {[
              ['Session', on ? <NumberFlow key="t" value={Math.floor(secs / 60)} format={{ minimumIntegerDigits: 2 }} suffix={`:${String(secs % 60).padStart(2, '0')}`} /> : '—'],
              ['Delay', on && server.delay != null ? <NumberFlow key="d" value={server.delay} suffix=" ms" /> : '—'],
              ['Exit IP', on ? '203.0.113.24' : '—'],
            ].map(([label, value]) => (
              <div key={label as string} className="flex flex-col gap-0.5">
                <span className="text-xs text-muted-foreground">{label}</span>
                <span className="num font-mono text-lg font-medium">{value}</span>
              </div>
            ))}
          </div>
          <div className="flex items-center gap-3">
            <motion.div whileTap={{ scale: 0.97 }} transition={{ type: 'spring', stiffness: 500, damping: 30 }}>
              <Button
                size="lg"
                onClick={onToggle}
                disabled={busy}
                variant={on ? 'outline' : 'default'}
                className={cn('relative h-10 min-w-36 overflow-hidden px-5', !on && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')}
              >
                {busy && <span className="shimmer absolute inset-0" aria-hidden />}
                <Power />
                {on ? 'Disconnect' : busy ? 'Connecting' : 'Connect'}
              </Button>
            </motion.div>
            <Tabs value={capture} onValueChange={(v) => setCapture(String(v))}>
              <TabsList>
                <TabsTrigger value="all">All apps</TabsTrigger>
                <TabsTrigger value="proxy">Browsers only</TabsTrigger>
              </TabsList>
            </Tabs>
          </div>
        </div>
      </div>
    </Card>
  )
}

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

export function ServersCard({ selected, onSelect }: { selected: string; onSelect: (id: string) => void }) {
  const [testing, setTesting] = useState(false)
  const [delays, setDelays] = useState(() => Object.fromEntries(SERVERS.map((s) => [s.id, s.delay])))
  const test = () => {
    setTesting(true)
    setTimeout(() => {
      setDelays(Object.fromEntries(SERVERS.map((s) => [s.id, s.delay == null ? null : s.delay + Math.round(Math.random() * 30 - 15)])))
      setTesting(false)
    }, 900)
  }
  return (
    <Card className="h-full gap-2 pb-0">
      <CardHeader>
        <CardTitle>Servers</CardTitle>
        <CardDescription>Main subscription · 14 servers</CardDescription>
        <CardAction>
          <Button variant="outline" size="sm" onClick={test} disabled={testing}>
            <RefreshCw className={cn(testing && 'animate-spin')} />
            Test all
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="min-h-0 flex-1 overflow-auto px-0">
        <Table>
          <TableHeader>
            <TableRow className="hover:bg-transparent">
              <TableHead className="pl-6">Server</TableHead>
              <TableHead>Location</TableHead>
              <TableHead>Protocol</TableHead>
              <TableHead className="pr-6 text-right">Delay</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {SERVERS.map((s) => {
              const sel = s.id === selected
              return (
                <TableRow key={s.id} data-state={sel ? 'selected' : undefined} onClick={() => onSelect(s.id)} className="cursor-pointer">
                  <TableCell className="pl-6 font-medium">
                    <span className="flex items-center gap-2">
                      <span className={cn('size-1.5 rounded-full', sel ? 'bg-[var(--protected)]' : 'bg-transparent')} />
                      {s.name}
                    </span>
                  </TableCell>
                  <TableCell className="text-muted-foreground">{s.city}</TableCell>
                  <TableCell>
                    <Badge variant="secondary" className="font-normal">
                      {s.protocol} {s.transport.split(' · ')[0]}
                    </Badge>
                  </TableCell>
                  <TableCell className="pr-6 text-right">{testing ? <span className="text-muted-foreground">…</span> : <Delay ms={delays[s.id]} />}</TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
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

export function RoutingCard() {
  const [mode, setMode] = useState('rule')
  const text: Record<string, string> = {
    rule: 'Local and allowed sites go direct, everything else through the server.',
    global: 'Every connection goes through the selected server.',
    direct: 'Nothing goes through the server. Handy for a quick comparison.',
  }
  return (
    <Card className="h-full gap-3">
      <CardHeader>
        <CardTitle>Routing</CardTitle>
        <CardDescription>{text[mode]}</CardDescription>
      </CardHeader>
      <CardContent>
        <Tabs value={mode} onValueChange={(v) => setMode(String(v))}>
          <TabsList className="w-full">
            <TabsTrigger value="rule">Smart</TabsTrigger>
            <TabsTrigger value="global">Global</TabsTrigger>
            <TabsTrigger value="direct">Direct</TabsTrigger>
          </TabsList>
        </Tabs>
      </CardContent>
    </Card>
  )
}

export const statIcons = { gauge: <Gauge />, wifi: <Wifi />, up: <ArrowUp />, shield: <ShieldCheck /> }
