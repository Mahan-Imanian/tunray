import { useEffect, useRef, useState, type ReactNode } from 'react'
import { Button, Spinner, Switch, Tooltip } from '@fluentui/react-components'
import {
  ArrowClockwise16Regular,
  ArrowDown16Regular,
  ArrowUp16Regular,
  CheckmarkCircle16Filled,
  Globe20Regular,
  Shield24Regular,
  ShieldCheckmark24Filled,
  Warning16Filled,
} from '@fluentui/react-icons'
import { ToggleGroup, ToggleGroupItem } from '@/components/ui/toggle-group'
import { Progress } from '@/components/ui/progress'
import { SERVERS, SITE_TESTS, delayTone, type Server } from '@/data'
import { cn } from '@/lib/utils'

export type ConnState = 'off' | 'connecting' | 'on'

const toneClass = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-muted-foreground' }

export function Delay({ ms, className }: { ms: number | null; className?: string }) {
  const tone = delayTone(ms)
  const lit = tone === 'ok' ? 3 : tone === 'warn' ? 2 : tone === 'bad' ? 1 : 0
  return (
    <span className={cn('num inline-flex items-center gap-1.5 text-[13px] font-semibold whitespace-nowrap', toneClass[tone], className)}>
      <span className="inline-flex h-3 items-end gap-[2px]" aria-hidden>
        {[5, 8, 12].map((h, i) => (
          <i key={h} className={cn('w-[3px] rounded-[1px]', i < lit ? 'bg-current' : 'bg-border')} style={{ height: h }} />
        ))}
      </span>
      {ms == null ? 'Timeout' : `${ms} ms`}
    </span>
  )
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-3 text-[13px]">
      <span className="text-muted-foreground">{label}</span>
      <span className="num truncate font-medium">{children}</span>
    </div>
  )
}

export function ConnectionCard({ state, server, onToggle }: { state: ConnState; server: Server; onToggle: () => void }) {
  const on = state === 'on'
  const busy = state === 'connecting'
  return (
    <div className="flex h-full items-center gap-5 pt-4">
      <div
        className={cn(
          'grid size-14 shrink-0 place-items-center rounded-2xl transition-colors duration-200',
          on ? 'bg-[var(--brand-soft)] text-[var(--brand-fg)]' : 'bg-muted text-muted-foreground',
        )}
      >
        {busy ? <Spinner size="small" /> : on ? <ShieldCheckmark24Filled /> : <Shield24Regular />}
      </div>
      <div className="min-w-0 flex-1">
        <p className="text-[24px] leading-tight font-semibold tracking-[-0.01em]" style={{ fontFamily: 'var(--font-display)' }} aria-live="polite">
          {on ? 'Connected' : busy ? 'Connecting…' : 'Not connected'}
        </p>
        <p className="mt-1 truncate text-[13px] text-muted-foreground">
          {on || busy ? (
            <>
              <span className="font-medium text-foreground">{server.name}</span> in {server.city} · {server.transport}
            </>
          ) : (
            'Your traffic goes out directly. Connect to route it through the selected server.'
          )}
        </p>
        <div className="mt-3 flex flex-wrap gap-x-6 gap-y-1 text-[13px] text-muted-foreground">
          {on ? (
            <>
              <span>
                Sites see <b className="num font-semibold text-foreground">203.0.113.24</b>
              </span>
              <span>
                Up for <b className="num font-semibold text-foreground">12 min</b>
              </span>
              <Delay ms={server.delay} />
            </>
          ) : (
            <span>Fallback if it fails: nl-ams-02, then home-vps</span>
          )}
        </div>
      </div>
      <Button appearance={on ? 'secondary' : 'primary'} size="large" disabled={busy} onClick={onToggle} className="min-w-32">
        {on ? 'Disconnect' : busy ? 'Connecting' : 'Connect'}
      </Button>
    </div>
  )
}

const MODES = [
  { id: 'rule', label: 'Smart', text: 'Local and allowed sites go direct, everything else through the server.' },
  { id: 'global', label: 'Global', text: 'Every connection goes through the selected server.' },
  { id: 'direct', label: 'Direct', text: 'Nothing goes through the server. Useful for a quick check.' },
] as const

export function ModeCard() {
  const [mode, setMode] = useState<string>('rule')
  const current = MODES.find((m) => m.id === mode)!
  return (
    <div className="flex h-full flex-col gap-3 pt-1">
      <ToggleGroup
        value={[mode]}
        onValueChange={(v: string[]) => v[0] && setMode(v[0])}
        className="grid w-full grid-cols-3 rounded-lg bg-muted p-1"
        aria-label="Proxy mode"
      >
        {MODES.map((m) => (
          <ToggleGroupItem
            key={m.id}
            value={m.id}
            className="h-8 rounded-md text-[13px] font-semibold text-muted-foreground data-[pressed]:bg-card data-[pressed]:text-foreground data-[pressed]:shadow-sm"
          >
            {m.label}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <p className="text-[13px] leading-snug text-muted-foreground">{current.text}</p>
    </div>
  )
}

export function NetworkCard() {
  const [mode, setMode] = useState<string>('vpn')
  return (
    <div className="flex h-full flex-col gap-3 pt-1">
      <ToggleGroup value={[mode]} onValueChange={(v: string[]) => v[0] && setMode(v[0])} className="grid w-full grid-cols-2 rounded-lg bg-muted p-1" aria-label="Traffic capture">
        {[
          ['vpn', 'VPN mode'],
          ['proxy', 'Proxy only'],
        ].map(([v, l]) => (
          <ToggleGroupItem key={v} value={v} className="h-8 rounded-md text-[13px] font-semibold text-muted-foreground data-[pressed]:bg-card data-[pressed]:text-foreground data-[pressed]:shadow-sm">
            {l}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
      <p className="text-[13px] leading-snug text-muted-foreground">
        {mode === 'vpn' ? 'Every app on this PC goes through the server, including games and Telegram.' : 'Only apps that use the Windows proxy setting, like most browsers.'}
      </p>
      <p className="mt-auto flex items-center gap-1.5 text-[12px] text-muted-foreground">
        {mode === 'vpn' ? (
          <>
            <CheckmarkCircle16Filled className="text-[var(--ok)]" /> Background service running, no admin prompt needed
          </>
        ) : (
          <>
            <CheckmarkCircle16Filled className="text-[var(--ok)]" /> System proxy set to 127.0.0.1:10808
          </>
        )}
      </p>
    </div>
  )
}

export function ServerCard({ selected, onSelect }: { selected: string; onSelect: (id: string) => void }) {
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
    <div className="flex h-full flex-col">
      <div className="-mx-2 flex min-h-0 flex-1 flex-col overflow-auto" role="radiogroup" aria-label="Quick switch">
        {SERVERS.map((s) => {
          const sel = s.id === selected
          return (
            <button
              key={s.id}
              type="button"
              role="radio"
              aria-checked={sel}
              onClick={() => onSelect(s.id)}
              className={cn(
                'grid min-h-11 cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3 rounded-lg px-2 text-left transition-colors duration-150',
                sel ? 'bg-[var(--brand-soft)]' : 'hover:bg-muted',
              )}
            >
              <span className="num grid h-[18px] min-w-[26px] place-items-center rounded-[5px] border bg-card px-1 text-[10.5px] font-bold text-muted-foreground">{s.country}</span>
              <span className="min-w-0">
                <Tooltip content={`${s.name} · ${s.city} · ${s.transport}`} relationship="description">
                  <span className={cn('block truncate text-[13.5px] font-semibold', sel && 'text-[var(--brand-fg)]')}>{s.name}</span>
                </Tooltip>
                <span className="block truncate text-[12px] text-muted-foreground">
                  {s.city} · {s.transport}
                </span>
              </span>
              {testing ? <Spinner size="extra-tiny" /> : <Delay ms={delays[s.id]} />}
            </button>
          )
        })}
      </div>
      <div className="flex items-center justify-between pt-2">
        <Button size="small" appearance="subtle" icon={<ArrowClockwise16Regular />} onClick={test} disabled={testing}>
          {testing ? 'Testing' : 'Test delay'}
        </Button>
        <Button size="small" appearance="transparent" className="text-[var(--brand-fg)]">
          All 14 servers
        </Button>
      </div>
    </div>
  )
}

export function TrafficCard({ active }: { active: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [now, setNow] = useState({ down: 3.1, up: 0.21 })
  const series = useRef<number[]>(Array.from({ length: 60 }, (_, i) => 1.5 + Math.sin(i / 5) * 0.8 + Math.abs(Math.sin(i * 12.9898)) * 0.6))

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
      ctx.clearRect(0, 0, w, h)
      const css = getComputedStyle(document.documentElement)
      const line = css.getPropertyValue('--primary').trim()
      const s = series.current
      const max = Math.max(...s) * 1.15
      ctx.beginPath()
      s.forEach((v, i) => {
        const x = (i / (s.length - 1)) * w
        const y = h - (v / max) * h
        if (i === 0) ctx.moveTo(x, y)
        else ctx.lineTo(x, y)
      })
      ctx.strokeStyle = line
      ctx.lineWidth = 1.75
      ctx.stroke()
      ctx.lineTo(w, h)
      ctx.lineTo(0, h)
      ctx.closePath()
      ctx.globalAlpha = 0.12
      ctx.fillStyle = line
      ctx.fill()
      ctx.globalAlpha = 1
    }
    draw()
    const ro = new ResizeObserver(draw)
    if (canvas.current) ro.observe(canvas.current)
    const id = window.setInterval(() => {
      if (document.hidden || !active) return
      const next = Math.max(0.2, series.current[series.current.length - 1] + (Math.random() - 0.5) * 0.9)
      series.current = [...series.current.slice(1), next]
      setNow({ down: Math.round(next * 10) / 10, up: Math.round(next * 70) / 1000 })
      draw()
    }, 1000)
    const mo = new MutationObserver(draw)
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'class'] })
    return () => {
      clearInterval(id)
      ro.disconnect()
      mo.disconnect()
    }
  }, [active])

  return (
    <div className="flex h-full flex-col gap-3">
      <canvas ref={canvas} className="min-h-0 w-full flex-1" aria-hidden />
      <div className="grid grid-cols-3 gap-3 text-[12px] text-muted-foreground">
        <span className="flex flex-col">
          <span className="flex items-center gap-1">
            <ArrowDown16Regular /> Down
          </span>
          <b className="num text-[17px] font-semibold text-foreground">{active ? `${now.down} MB/s` : '0 KB/s'}</b>
        </span>
        <span className="flex flex-col">
          <span className="flex items-center gap-1">
            <ArrowUp16Regular /> Up
          </span>
          <b className="num text-[17px] font-semibold text-foreground">{active ? `${Math.round(now.up * 1000)} KB/s` : '0 KB/s'}</b>
        </span>
        <span className="flex flex-col">
          <span>Today</span>
          <b className="num text-[17px] font-semibold text-foreground">1.4 GB</b>
        </span>
      </div>
    </div>
  )
}

export function SubscriptionCard() {
  return (
    <div className="flex h-full flex-col gap-3 pt-1">
      <div className="flex items-baseline justify-between gap-2">
        <span className="truncate text-[14px] font-semibold">Main subscription</span>
        <span className="num text-[12px] text-muted-foreground">14 servers</span>
      </div>
      <Progress value={38} className="h-2" aria-label="Data left" />
      <div className="flex flex-col gap-1.5">
        <Row label="Data left">38 GB of 100 GB</Row>
        <Row label="Renews">7 December</Row>
        <Row label="Updated">2 hours ago</Row>
      </div>
    </div>
  )
}

export function SiteTestsCard() {
  return (
    <div className="grid h-full grid-cols-2 content-start gap-2 pt-1">
      {SITE_TESTS.map((t) => (
        <div key={t.name} className="flex flex-col gap-0.5 rounded-lg bg-muted px-3 py-2">
          <span className="text-[12px] text-muted-foreground">{t.name}</span>
          <Delay ms={t.delay} />
        </div>
      ))}
    </div>
  )
}

export function IpCard() {
  const [state, setState] = useState<'idle' | 'busy' | 'done'>('idle')
  return (
    <div className="flex h-full flex-col gap-2 pt-1">
      {state === 'done' ? (
        <>
          <Row label="Address">203.0.113.24</Row>
          <Row label="Location">Frankfurt, Germany</Row>
          <Row label="Network">Example Hosting GmbH</Row>
        </>
      ) : (
        <p className="text-[13px] leading-snug text-muted-foreground">Checks once with one service when you ask. Nothing runs in the background.</p>
      )}
      <div className="mt-auto">
        <Button size="small" icon={state === 'busy' ? <Spinner size="extra-tiny" /> : <Globe20Regular />} onClick={() => { setState('busy'); setTimeout(() => setState('done'), 700) }}>
          {state === 'done' ? 'Check again' : 'Check my IP'}
        </Button>
      </div>
    </div>
  )
}

export function CoreCard() {
  const [auto, setAuto] = useState(true)
  return (
    <div className="flex h-full flex-col gap-1.5 pt-1">
      <Row label="Engine">Xray-core 26.11.9</Row>
      <Row label="Running for">3 h 12 min</Row>
      <Row label="Memory">48 MB</Row>
      <div className="mt-auto flex items-center justify-between">
        <Switch checked={auto} onChange={(_, d) => setAuto(d.checked)} label="Staged updates" />
        <span className="flex items-center gap-1 text-[12px] text-muted-foreground">
          <Warning16Filled className="text-[var(--warn)]" /> 26.11.10 waiting
        </span>
      </div>
    </div>
  )
}
