// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useMemo, useRef, useState } from 'react'
import { Activity, Cable, Eraser, Maximize2, Minimize2, Pause, Play, ScrollText, Search, X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Tabs, TabsContent } from '@/components/ui/tabs'
import { TrafficChart } from './TrafficChart'
import { cn } from '@/lib/utils'

type Level = 'info' | 'warn' | 'error' | 'debug'
type Line = { id: number; t: string; level: Level; text: string }

const SAMPLES: [Level, string][] = [
  ['info', '[xray] accepted tcp:www.google.com:443 [socks -> proxy]'],
  ['info', '[xray] accepted tcp:api.telegram.org:443 [socks -> proxy]'],
  ['debug', '[dns] www.youtube.com -> 142.250.0.0 via 1.1.1.1 (proxy)'],
  ['info', '[xray] accepted udp:149.154.167.51:443 [tun -> proxy]'],
  ['warn', '[xray] slow handshake to tr-ist-03: 312 ms'],
  ['info', '[route] www.digikala.example -> direct (geosite:ir)'],
  ['error', '[xray] ae-dxb-01: reality verification failed, server rejected client hello'],
  ['debug', '[tun] 38 open connections, 12 apps'],
]

const CONNS = [
  ['Telegram.exe', 'api.telegram.org:443', 'proxy', 'de-fra-01', '18.2 MB'],
  ['chrome.exe', 'www.youtube.com:443', 'proxy', 'de-fra-01', '412 MB'],
  ['chrome.exe', 'github.com:443', 'proxy', 'de-fra-01', '3.1 MB'],
  ['Discord.exe', 'gateway.discord.gg:443', 'proxy', 'de-fra-01', '1.2 MB'],
  ['svchost.exe', 'time.windows.com:123', 'direct', '—', '1 KB'],
  ['Code.exe', 'marketplace.visualstudio.com:443', 'proxy', 'de-fra-01', '24 MB'],
]

function now() {
  const d = new Date()
  return d.toTimeString().slice(0, 8)
}

export function BottomPanel({ active, tab, setTab, maximized, onMaximize, onClose }: { active: boolean; tab: string; setTab: (t: string) => void; maximized: boolean; onMaximize: () => void; onClose: () => void }) {
  const [lines, setLines] = useState<Line[]>(() => SAMPLES.map(([level, text], i) => ({ id: i, t: now(), level, text })))
  const [paused, setPaused] = useState(false)
  const [filter, setFilter] = useState('')
  const [levels, setLevels] = useState<Set<Level>>(new Set(['info', 'warn', 'error']))
  const box = useRef<HTMLDivElement>(null)
  const seq = useRef(100)

  useEffect(() => {
    if (!active || paused) return
    const id = setInterval(() => {
      if (document.hidden) return
      const [level, text] = SAMPLES[Math.floor(Math.random() * SAMPLES.length)]
      setLines((l) => [...l.slice(-1999), { id: seq.current++, t: now(), level, text }])
    }, 900)
    return () => clearInterval(id)
  }, [active, paused])

  const shown = useMemo(() => {
    let re: RegExp | null = null
    try {
      re = filter ? new RegExp(filter, 'i') : null
    } catch {
      re = null
    }
    return lines.filter((l) => levels.has(l.level) && (!re || re.test(l.text)))
  }, [lines, levels, filter])

  useEffect(() => {
    const el = box.current
    if (el && !paused) el.scrollTop = el.scrollHeight
  }, [shown, paused])

  const counts = (lv: Level) => lines.filter((l) => l.level === lv).length
  const color: Record<Level, string> = { info: 'text-muted-foreground', debug: 'text-muted-foreground/60', warn: 'text-[var(--warn)]', error: 'text-[var(--bad)]' }

  return (
    <Tabs value={tab} onValueChange={(v) => setTab(String(v))} className="flex h-full min-h-0 flex-col gap-0">
      <div className="flex h-9 shrink-0 items-stretch gap-2 border-b pr-2 pl-1">
        <div className="flex items-stretch" role="tablist" aria-label="Panel">
          {[
            ['logs', 'Logs', ScrollText, lines.filter((l) => l.level === 'error').length, 'error'],
            ['conns', 'Connections', Cable, active ? CONNS.length : 0, 'count'],
            ['traffic', 'Traffic', Activity, 0, 'none'],
          ].map(([id, text, Icon, n, kind]) => {
            const I = Icon as typeof ScrollText
            const on = tab === id
            return (
              <button
                key={id as string}
                type="button"
                role="tab"
                aria-selected={on}
                onClick={() => setTab(id as string)}
                className={cn(
                  'relative flex cursor-pointer items-center gap-1.5 px-3 text-xs font-medium transition-colors',
                  on ? 'text-foreground after:absolute after:inset-x-3 after:bottom-0 after:h-0.5 after:rounded-full after:bg-[var(--protected)]' : 'text-muted-foreground hover:text-foreground',
                )}
              >
                <I className="size-3.5" />
                {text as string}
                {(n as number) > 0 && (
                  <span className={cn('num rounded-full px-1.5 font-mono text-[10px] leading-4', kind === 'error' ? 'bg-[var(--bad)]/15 text-[var(--bad)]' : 'bg-muted text-muted-foreground')}>{n as number}</span>
                )}
              </button>
            )
          })}
        </div>
        {tab === 'logs' && (
          <div className="ml-auto flex items-center gap-1.5 py-1.5">
            {(['error', 'warn', 'info', 'debug'] as Level[]).map((lv) => (
              <button
                key={lv}
                type="button"
                onClick={() => {
                  const n = new Set(levels)
                  if (n.has(lv)) n.delete(lv)
                  else n.add(lv)
                  setLevels(n)
                }}
                className={cn('num h-6 cursor-pointer rounded-md border px-2 text-[11px] capitalize transition-colors', levels.has(lv) ? 'bg-muted text-foreground' : 'text-muted-foreground/60')}
              >
                {lv} {counts(lv)}
              </button>
            ))}
            <div className="relative w-44">
              <Search className="pointer-events-none absolute top-1/2 left-2 size-3 -translate-y-1/2 text-muted-foreground" />
              <Input value={filter} onChange={(e) => setFilter(e.target.value)} placeholder="Filter (regex)" className="h-6 pl-6 font-mono text-[11px]" />
            </div>
            <Button variant="ghost" size="icon-xs" onClick={() => setPaused((p) => !p)} aria-label={paused ? 'Resume' : 'Pause'}>
              {paused ? <Play /> : <Pause />}
            </Button>
            <Button variant="ghost" size="icon-xs" onClick={() => setLines([])} aria-label="Clear logs">
              <Eraser />
            </Button>
          </div>
        )}
        <div className={cn('flex items-center gap-0.5 py-1.5', tab !== 'logs' && 'ml-auto')}>
          <div className="mx-1 h-4 w-px bg-border" />
          <Button variant="ghost" size="icon-xs" onClick={onMaximize} aria-label={maximized ? 'Restore panel' : 'Maximise panel'}>
            {maximized ? <Minimize2 /> : <Maximize2 />}
          </Button>
          <Button variant="ghost" size="icon-xs" onClick={onClose} aria-label="Close panel">
            <X />
          </Button>
        </div>
      </div>
      <TabsContent value="logs" className="min-h-0 flex-1">
        <div ref={box} className="h-full overflow-auto px-3 py-1.5 font-mono text-[11.5px] leading-[1.7]">
          {shown.map((l) => (
            <div key={l.id} className="flex gap-3 whitespace-nowrap">
              <span className="text-muted-foreground/50">{l.t}</span>
              <span className={cn('w-10 shrink-0 uppercase', color[l.level])}>{l.level}</span>
              <span className={cn(l.level === 'error' ? 'text-[var(--bad)]' : 'text-foreground/85')}>{l.text}</span>
            </div>
          ))}
          {shown.length === 0 && <p className="py-4 text-muted-foreground">No log lines match.</p>}
        </div>
      </TabsContent>
      <TabsContent value="conns" className="min-h-0 flex-1 overflow-auto">
        <div className="grid grid-cols-[1.1fr_2fr_0.7fr_1fr_0.7fr] gap-x-3 px-3 py-1 text-xs">
          {['Process', 'Destination', 'Route', 'Server', 'Data'].map((h) => (
            <span key={h} className="py-1 font-medium text-muted-foreground">{h}</span>
          ))}
          {active &&
            CONNS.map((c) => c.map((v, i) => (
              <span key={c[1] + i} className={cn('truncate border-t py-1.5', i === 2 && (v === 'proxy' ? 'text-[var(--protected)]' : 'text-muted-foreground'), (i === 1 || i === 4) && 'font-mono')}>
                {v}
              </span>
            )))}
        </div>
      </TabsContent>
      <TabsContent value="traffic" className="min-h-0 flex-1">
        <TrafficChart active={active} />
      </TabsContent>
    </Tabs>
  )
}
