import { useEffect, useRef, useState, type ReactNode } from 'react'
import { AnimatePresence, motion, useReducedMotion } from 'motion/react'
import { ArrowClockwise16Regular, ArrowDown16Regular, ArrowUp16Regular, Checkmark16Filled, Globe16Regular, Power20Regular, Warning16Filled } from '@fluentui/react-icons'
import { Progress } from '@/components/ui/progress'
import { RouteMap } from './RouteMap'
import { Btn, Segmented, Spin } from './ui-kit'
import { SERVERS, SITE_TESTS, delayTone, type Server } from '@/data'
import { cn } from '@/lib/utils'

export type ConnState = 'off' | 'connecting' | 'on'

const toneText = { ok: 'text-[var(--ok)]', warn: 'text-[var(--warn)]', bad: 'text-[var(--bad)]', none: 'text-[var(--text-4)]' }

export function Delay({ ms, className }: { ms: number | null; className?: string }) {
  const tone = delayTone(ms)
  const lit = tone === 'ok' ? 3 : tone === 'warn' ? 2 : tone === 'bad' ? 1 : 0
  return (
    <span className={cn('num inline-flex items-center gap-1.5 text-[12.5px] font-medium whitespace-nowrap', toneText[tone], className)}>
      <span className="inline-flex h-[11px] items-end gap-[2px]" aria-hidden>
        {[4, 7, 11].map((h, i) => (
          <i key={h} className={cn('w-[3px] rounded-[1px]', i < lit ? 'bg-current' : 'bg-[var(--border-2)]')} style={{ height: h }} />
        ))}
      </span>
      {ms == null ? 'Timeout' : `${ms} ms`}
    </span>
  )
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-baseline justify-between gap-3 text-[13px]">
      <span className="text-[var(--text-3)]">{label}</span>
      <span className="num truncate font-medium text-[var(--text-1)]">{children}</span>
    </div>
  )
}

function useClock(running: boolean) {
  const [s, setS] = useState(0)
  useEffect(() => {
    if (!running) return
    const id = setInterval(() => setS((v) => v + 1), 1000)
    return () => {
      clearInterval(id)
      setS(0)
    }
  }, [running])
  const m = Math.floor(s / 60)
  return `${String(m).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`
}

export function HeroCard({ state, server, onToggle }: { state: ConnState; server: Server; onToggle: () => void }) {
  const on = state === 'on'
  const busy = state === 'connecting'
  const clock = useClock(on)
  const [capture, setCapture] = useState<'vpn' | 'proxy'>('vpn')
  const reduce = useReducedMotion()
  const fallbacks = SERVERS.filter((s) => s.id !== server.id && s.delay != null).slice(0, 3)

  return (
    <div className="relative h-full overflow-hidden">
      <div className="absolute inset-0">
        <RouteMap server={server} fallbacks={fallbacks} state={state} />
      </div>
      <div className="pointer-events-none absolute inset-0 bg-gradient-to-r from-[var(--surface-1)] via-[color-mix(in_oklab,var(--surface-1)_70%,transparent)] to-transparent" />
      <div className="relative flex h-full flex-col justify-between p-6">
        <div className="flex flex-col gap-1.5">
          <span className={cn('inline-flex items-center gap-2 text-[12.5px] font-medium', on ? 'text-[var(--accent-a)]' : busy ? 'text-[var(--warn)]' : 'text-[var(--text-3)]')}>
            <span className={cn('size-1.5 rounded-full', on ? 'bg-[var(--accent-a)]' : busy ? 'bg-[var(--warn)]' : 'bg-[var(--text-4)]')} />
            {on ? 'Protected' : busy ? 'Connecting' : 'Not protected'}
          </span>
          <AnimatePresence mode="wait" initial={false}>
            <motion.h2
              key={state}
              initial={{ opacity: 0, y: reduce ? 0 : 6 }}
              animate={{ opacity: 1, y: 0 }}
              exit={{ opacity: 0, y: reduce ? 0 : -6 }}
              transition={{ duration: 0.18, ease: [0.25, 0.46, 0.45, 0.94] }}
              className="text-[30px] leading-[1.1] font-semibold tracking-[-0.022em] text-[var(--text-1)]"
            >
              {on ? `Connected to ${server.city}` : busy ? `Reaching ${server.city}…` : 'Not connected'}
            </motion.h2>
          </AnimatePresence>
          <p className="max-w-[420px] text-[13px] text-[var(--text-3)]">
            {on || busy ? (
              <>
                <span className="font-medium text-[var(--text-2)]">{server.name}</span> · {server.transport}
              </>
            ) : (
              'Traffic goes out directly. Connect picks the fastest working server and falls back on its own.'
            )}
          </p>
        </div>

        <div className="flex flex-col gap-4">
          {on && (
            <div className="flex gap-8 text-[12px] text-[var(--text-3)]">
              <span className="flex flex-col gap-0.5">
                Session<b className="num text-[17px] font-semibold text-[var(--text-1)]">{clock}</b>
              </span>
              <span className="flex flex-col gap-0.5">
                Delay<b className="num text-[17px] font-semibold text-[var(--text-1)]">{server.delay} ms</b>
              </span>
              <span className="flex flex-col gap-0.5">
                Sites see<b className="num text-[17px] font-semibold text-[var(--text-1)]">203.0.113.24</b>
              </span>
            </div>
          )}
          <div className="flex items-center gap-3">
            <motion.button
              type="button"
              onClick={onToggle}
              disabled={busy}
              whileTap={{ scale: 0.97 }}
              transition={{ type: 'spring', stiffness: 500, damping: 30 }}
              className={cn(
                'relative inline-flex h-11 min-w-40 cursor-pointer items-center justify-center gap-2 overflow-hidden rounded-xl px-5 text-[14px] font-semibold transition-colors duration-200 disabled:cursor-default',
                on ? 'border border-[var(--border-2)] bg-[var(--surface-3)] text-[var(--text-1)] hover:bg-[var(--hover)]' : 'bg-[var(--accent-a)] text-[var(--accent-ink)] hover:brightness-110',
              )}
            >
              {busy && <span className="shimmer absolute inset-0" aria-hidden />}
              <Power20Regular />
              {on ? 'Disconnect' : busy ? 'Connecting' : 'Connect'}
            </motion.button>
            <div className="w-52">
              <Segmented
                label="How traffic is captured"
                value={capture}
                onChange={setCapture}
                options={[
                  { value: 'vpn', label: 'All apps' },
                  { value: 'proxy', label: 'Browsers only' },
                ]}
              />
            </div>
          </div>
        </div>
      </div>
    </div>
  )
}

function ScoreRing({ score }: { score: number }) {
  const r = 34
  const c = 2 * Math.PI * r
  return (
    <svg viewBox="0 0 84 84" className="size-[84px] -rotate-90">
      <circle cx="42" cy="42" r={r} fill="none" stroke="var(--border-1)" strokeWidth="6" />
      <motion.circle
        cx="42"
        cy="42"
        r={r}
        fill="none"
        stroke="var(--accent-a)"
        strokeWidth="6"
        strokeLinecap="round"
        strokeDasharray={c}
        initial={{ strokeDashoffset: c }}
        animate={{ strokeDashoffset: c * (1 - score / 100) }}
        transition={{ duration: 0.9, ease: [0.22, 1, 0.36, 1] }}
      />
    </svg>
  )
}

export function HealthCard({ state }: { state: ConnState }) {
  const on = state === 'on'
  const score = on ? 96 : state === 'connecting' ? 40 : 0
  const checks = [
    { label: 'DNS leaks', value: on ? 'None found' : 'Not checked', ok: on },
    { label: 'IPv6 traffic', value: on ? 'Blocked' : 'Exposed', ok: on },
    { label: 'Sites reachable', value: on ? '4 of 4' : '—', ok: on },
    { label: 'Kill switch', value: 'Armed', ok: true },
  ]
  return (
    <div className="flex h-full flex-col gap-4">
      <div className="flex items-center gap-4">
        <div className="relative grid place-items-center">
          <ScoreRing score={score} />
          <span className="num absolute text-[22px] font-semibold tracking-[-0.02em] text-[var(--text-1)]">{on ? score : '–'}</span>
        </div>
        <div className="flex flex-col gap-0.5">
          <span className="text-[15px] font-semibold text-[var(--text-1)]">{on ? 'Everything looks good' : state === 'connecting' ? 'Checking…' : 'Not protected yet'}</span>
          <span className="text-[12.5px] text-[var(--text-3)]">{on ? 'Checked 8 seconds ago' : 'Connect to run the checks'}</span>
        </div>
      </div>
      <div className="flex flex-col divide-y divide-[var(--border-1)] border-t border-[var(--border-1)]">
        {checks.map((c) => (
          <div key={c.label} className="flex h-9 items-center justify-between text-[13px]">
            <span className="text-[var(--text-2)]">{c.label}</span>
            <span className={cn('inline-flex items-center gap-1.5 font-medium', c.ok ? 'text-[var(--text-1)]' : 'text-[var(--text-3)]')}>
              {c.ok ? <Checkmark16Filled className="text-[var(--ok)]" /> : <Warning16Filled className="text-[var(--warn)]" />}
              {c.value}
            </span>
          </div>
        ))}
      </div>
    </div>
  )
}

export function ModeCard() {
  const [mode, setMode] = useState<'rule' | 'global' | 'direct'>('rule')
  const text = {
    rule: 'Local and allowed sites go direct, everything else through the server.',
    global: 'Every connection goes through the selected server.',
    direct: 'Nothing goes through the server. Handy for a quick comparison.',
  }
  return (
    <div className="flex h-full flex-col gap-3">
      <Segmented
        label="Routing"
        value={mode}
        onChange={setMode}
        options={[
          { value: 'rule', label: 'Smart' },
          { value: 'global', label: 'Global' },
          { value: 'direct', label: 'Direct' },
        ]}
      />
      <p className="text-[12.5px] leading-snug text-[var(--text-3)]">{text[mode]}</p>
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
      <div className="-mx-2 flex min-h-0 flex-1 flex-col gap-px overflow-auto" role="radiogroup" aria-label="Servers">
        {SERVERS.map((s) => {
          const sel = s.id === selected
          return (
            <button
              key={s.id}
              type="button"
              role="radio"
              aria-checked={sel}
              title={`${s.name} · ${s.city} · ${s.transport}`}
              onClick={() => onSelect(s.id)}
              className={cn(
                'group grid h-[38px] shrink-0 cursor-pointer grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3 rounded-lg px-2 text-left transition-colors duration-150',
                sel ? 'bg-[var(--accent-soft)]' : 'hover:bg-[var(--hover)]',
              )}
            >
              <span className={cn('size-1.5 rounded-full', sel ? 'bg-[var(--accent-a)]' : 'bg-transparent')} />
              <span className="flex min-w-0 items-baseline gap-2">
                <span className={cn('shrink-0 text-[13px] font-medium', sel ? 'text-[var(--text-1)]' : 'text-[var(--text-2)]')}>{s.name}</span>
                <span className="truncate text-[12px] text-[var(--text-4)]">
                  {s.city} · {s.transport}
                </span>
              </span>
              {testing ? <Spin className="text-[var(--text-3)]" /> : <Delay ms={delays[s.id]} />}
            </button>
          )
        })}
      </div>
      <div className="flex items-center justify-between pt-2">
        <Btn size="sm" variant="ghost" icon={<ArrowClockwise16Regular />} onClick={test} disabled={testing}>
          {testing ? 'Testing' : 'Test all'}
        </Btn>
        <Btn size="sm" variant="ghost">
          All 14 servers
        </Btn>
      </div>
    </div>
  )
}

export function TrafficCard({ active }: { active: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [now, setNow] = useState({ down: 3.1, up: 0.21 })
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
      const line = getComputedStyle(document.documentElement).getPropertyValue('--accent-a').trim() || '#3ddbb0'
      const s = series.current
      const max = Math.max(...s) * 1.2
      const pts = s.map((v, i) => [(i / (s.length - 1)) * w, h - (v / max) * h] as const)
      const grad = ctx.createLinearGradient(0, 0, 0, h)
      grad.addColorStop(0, line + '40')
      grad.addColorStop(1, line + '00')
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
      const [lx, ly] = pts[pts.length - 1]
      ctx.beginPath()
      ctx.arc(lx - 2, ly, 3, 0, Math.PI * 2)
      ctx.fillStyle = line
      ctx.fill()
    }
    draw()
    const ro = new ResizeObserver(draw)
    if (canvas.current) ro.observe(canvas.current)
    const mo = new MutationObserver(draw)
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'data-theme'] })
    const id = window.setInterval(() => {
      if (document.hidden || !active) return
      const next = Math.max(0.2, series.current[series.current.length - 1] + (Math.random() - 0.5) * 0.8)
      series.current = [...series.current.slice(1), next]
      setNow({ down: Math.round(next * 10) / 10, up: Math.round(next * 70) / 1000 })
      draw()
    }, 1000)
    return () => {
      clearInterval(id)
      ro.disconnect()
      mo.disconnect()
    }
  }, [active])

  return (
    <div className="flex h-full gap-5">
      <div className="flex w-28 shrink-0 flex-col justify-center gap-3 text-[12px] text-[var(--text-3)]">
        <span className="flex flex-col">
          <span className="flex items-center gap-1"><ArrowDown16Regular /> Down</span>
          <b className="num text-[18px] font-semibold tracking-[-0.015em] text-[var(--text-1)]">{active ? `${now.down} MB/s` : '0 KB/s'}</b>
        </span>
        <span className="flex flex-col">
          <span className="flex items-center gap-1"><ArrowUp16Regular /> Up</span>
          <b className="num text-[18px] font-semibold tracking-[-0.015em] text-[var(--text-1)]">{active ? `${Math.round(now.up * 1000)} KB/s` : '0 KB/s'}</b>
        </span>
      </div>
      <canvas ref={canvas} className="min-h-0 min-w-0 flex-1" aria-hidden />
    </div>
  )
}

export function SubscriptionCard() {
  return (
    <div className="flex h-full flex-col gap-2.5">
      <span className="num text-[18px] font-semibold tracking-[-0.015em] text-[var(--text-1)]">38 GB <span className="text-[13px] font-medium text-[var(--text-3)]">left of 100</span></span>
      <Progress value={38} className="h-1.5 bg-[var(--surface-3)] [&_[data-slot=progress-indicator]]:bg-[var(--accent-a)]" aria-label="Data left" />
      <span className="truncate text-[12px] text-[var(--text-3)]">Main subscription · renews 7 Dec</span>
    </div>
  )
}

export function SiteTestsCard() {
  return (
    <div className="grid h-full grid-cols-2 content-start gap-2">
      {SITE_TESTS.map((t) => (
        <div key={t.name} className="flex items-center justify-between rounded-lg bg-[var(--surface-2)] px-3 py-2 shadow-[inset_0_0_0_1px_var(--border-1)]">
          <span className="text-[12.5px] text-[var(--text-2)]">{t.name}</span>
          <Delay ms={t.delay} />
        </div>
      ))}
    </div>
  )
}

export function IpCard() {
  const [state, setState] = useState<'idle' | 'busy' | 'done'>('idle')
  return (
    <div className="flex h-full flex-col gap-2">
      {state === 'done' ? (
        <>
          <Row label="Address">203.0.113.24</Row>
          <Row label="Location">Frankfurt, Germany</Row>
        </>
      ) : (
        <p className="text-[12.5px] leading-snug text-[var(--text-3)]">Checks once with one service when you ask.</p>
      )}
      <div className="mt-auto">
        <Btn size="sm" icon={state === 'busy' ? <Spin /> : <Globe16Regular />} onClick={() => { setState('busy'); setTimeout(() => setState('done'), 700) }}>
          {state === 'done' ? 'Check again' : 'Check my IP'}
        </Btn>
      </div>
    </div>
  )
}

export function CoreCard() {
  return (
    <div className="flex h-full flex-col gap-1.5">
      <Row label="Engine">Xray-core 26.11.9</Row>
      <Row label="Running for">3 h 12 min</Row>
      <Row label="Memory">48 MB</Row>
    </div>
  )
}
