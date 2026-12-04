// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useMemo, useRef, useState } from 'react'
import { AnimatePresence, LayoutGroup, motion, useReducedMotion } from 'motion/react'
import { Toaster, toast } from 'sonner'
import { Activity, AlertTriangle, ArrowDown, ArrowUp, ChevronsUpDown, House, Link2, Loader2, Play, Plus, Power, Route, Search, SearchX, Server as ServerIcon, Settings } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import type { DirectionProps } from './Directions'
import { filterServers, type Filter } from './shared'
import { simulateTest, type Server } from '@/data'

const CSS = `
.hy { --accent:#0b63ce; --accent-ink:#4c9dff; --bg:#141416; --panel:#1c1c1e; --raised:#232326; --line:rgba(255,255,255,.08); --line2:rgba(255,255,255,.14);
  --t1:#f2f2f7; --t2:#a1a1a8; --t3:#8e8e95; --ok:#32d74b;
  font-family:"Segoe UI Variable Text","Segoe UI",-apple-system,system-ui,sans-serif; font-size:13px; line-height:18px; color:var(--t1); background:var(--bg); height:100%; display:flex; gap:8px; padding:8px; }
.hy * { box-sizing:border-box; }
.hy button { font:inherit; color:inherit; }
.hy :focus-visible { outline:2px solid var(--accent-ink); outline-offset:2px; }
.hy .side { width:232px; flex:none; border-radius:14px; background:color-mix(in srgb, var(--panel) 88%, transparent); backdrop-filter:blur(30px) saturate(1.5); box-shadow:inset 0 0 0 1px var(--line), 0 10px 30px rgba(0,0,0,.35); display:flex; flex-direction:column; padding:12px 10px; min-height:0; }
.hy .brand { display:flex; align-items:center; gap:10px; padding:4px 8px 14px; font-weight:600; font-size:14px; }
.hy .brand i { width:26px; height:26px; border-radius:8px; background:var(--accent); display:grid; place-items:center; color:#fff; }
.hy .sec { font-size:12px; line-height:16px; font-weight:500; color:var(--t2); padding:14px 10px 6px; }
.hy .nav { display:flex; align-items:center; gap:10px; width:100%; height:32px; padding:0 10px; border-radius:8px; border:0; background:none; cursor:pointer; text-align:left; transition:background-color .15s; }
.hy .nav svg { width:16px; height:16px; color:var(--t2); flex:none; }
.hy .nav:hover { background:rgba(255,255,255,.06); }
.hy .nav[aria-current] { background:rgba(255,255,255,.1); font-weight:500; }
.hy .nav[aria-current] svg { color:var(--accent-ink); }
.hy .cnt { margin-left:auto; min-width:22px; height:20px; padding:0 6px; border-radius:10px; background:rgba(255,255,255,.08); color:var(--t2); font-size:12px; display:grid; place-items:center; font-variant-numeric:tabular-nums; }
.hy [data-slot=switch][data-unchecked] { background:#7c7c84 !important; }
.hy [data-slot=switch]:focus-visible { outline:none; box-shadow:0 0 0 2px #1c1c1e, 0 0 0 4px #4c9dff !important; }
.hy .conn { margin-top:auto; border-radius:12px; padding:12px; background:rgba(255,255,255,.05); box-shadow:inset 0 0 0 1px var(--line); }
.hy .conn.on { background:color-mix(in srgb, var(--ok) 10%, transparent); box-shadow:inset 0 0 0 1px color-mix(in srgb, var(--ok) 30%, transparent); }
.hy .conn .t { font-weight:600; }
.hy .conn .s { font-size:12px; color:var(--t2); }
.hy .main { flex:1; min-width:0; display:flex; flex-direction:column; border-radius:14px; background:var(--panel); box-shadow:inset 0 0 0 1px var(--line); overflow:hidden; }
.hy .bar { display:flex; align-items:center; gap:12px; padding:18px 20px 12px; }
.hy .bar h1 { font-size:22px; line-height:28px; font-weight:700; letter-spacing:-.2px; margin:0; }
.hy .bar .sub { color:var(--t2); }
.hy .search { display:flex; align-items:center; gap:8px; height:32px; width:240px; border-radius:8px; background:rgba(255,255,255,.07); box-shadow:inset 0 0 0 1px var(--line); padding:0 10px; color:var(--t2); }
.hy .search:focus-within { box-shadow:inset 0 0 0 2px var(--accent-ink); }
.hy .search input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--t1); font:inherit; }
.hy .btn { height:32px; padding:0 14px; border-radius:8px; border:0; display:inline-flex; align-items:center; gap:8px; font-weight:500; cursor:pointer; transition:background-color .15s, transform .1s; white-space:nowrap; }
.hy .btn:active { transform:scale(.98); }
.hy .btn.ghost { background:rgba(255,255,255,.08); }
.hy .btn.ghost:hover { background:rgba(255,255,255,.13); }
.hy .btn[aria-disabled="true"] { cursor:default; }
.hy .btn.test { width:176px; justify-content:flex-start; }
.hy .btn.test svg { flex:none; }
.hy .btn .track { flex:none; width:56px; height:4px; border-radius:2px; background:rgba(255,255,255,.14); overflow:hidden; }
.hy .btn .track i { display:block; height:100%; background:var(--accent-ink); border-radius:2px; transition:width .12s linear; }
.hy kbd { font:inherit; font-size:11px; color:var(--t2); padding:1px 5px; border-radius:4px; box-shadow:inset 0 0 0 1px var(--line2); }
.hy .row2 { display:flex; align-items:center; gap:12px; padding:0 20px 12px; }
.hy .seg { display:inline-flex; padding:3px; border-radius:9px; background:rgba(255,255,255,.07); box-shadow:inset 0 0 0 1px var(--line); }
.hy .seg button { position:relative; height:28px; padding:0 14px; border:0; background:none; border-radius:7px; cursor:pointer; color:var(--t2); font-weight:500; }
.hy .seg button[aria-checked="true"] { color:var(--t1); }
.hy .seg .thumb { position:absolute; inset:0; border-radius:7px; background:#3a3a3e; box-shadow:0 1px 2px rgba(0,0,0,.4), inset 0 0 0 1px rgba(255,255,255,.08); }
.hy .seg .lab { position:relative; display:flex; align-items:center; gap:6px; }
.hy .seg .n { font-size:12px; color:#b0b0b6; font-variant-numeric:tabular-nums; }
.hy .seg button[aria-checked="true"] .n { color:#c7c7cc; }
.hy .body { flex:1; min-height:0; display:flex; border-top:1px solid var(--line); }
.hy .listwrap { flex:1; min-width:0; display:flex; flex-direction:column; }
.hy .cols { display:grid; grid-template-columns:44px minmax(0,1fr) 140px 84px 104px; align-items:center; }
.hy .thead { height:32px; padding:0 12px; color:var(--t2); font-size:12px; font-weight:500; border-bottom:1px solid var(--line); }
.hy .thead button { border:0; background:none; cursor:pointer; display:inline-flex; align-items:center; gap:4px; color:inherit; font:inherit; justify-self:end; border-radius:4px; }
.hy .list { flex:1; overflow:auto; outline:none; padding:4px 6px; }
.hy .row { position:relative; height:52px; padding:0 6px; border-radius:9px; cursor:pointer; }
.hy .row:hover .bgh { opacity:1; }
.hy .row .bgh { position:absolute; inset:0; border-radius:9px; background:rgba(255,255,255,.05); opacity:0; transition:opacity .12s; }
.hy .row .sel { position:absolute; inset:0; border-radius:9px; background:var(--accent); transition:background-color .15s; }
.hy .list:not(:focus-within) .row .sel { background:#3a3a3e; }
.hy .row > span:not(.sel):not(.bgh) { position:relative; }
.hy .list:focus-visible .row.active { box-shadow:0 0 0 2px var(--accent-ink), 0 0 0 4px var(--panel); }
.hy .flag { width:32px; height:32px; border-radius:8px; display:grid; place-items:center; font-size:11px; font-weight:600; background:rgba(255,255,255,.09); }
.hy .nm { font-weight:500; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; display:flex; align-items:center; gap:8px; }
.hy .sb { font-size:12px; color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.hy .proto { color:var(--t2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; padding-right:8px; }
.hy .ms { text-align:right; font-variant-numeric:tabular-nums; }
.hy .pill { justify-self:end; display:inline-flex; align-items:center; gap:6px; height:22px; padding:0 9px; border-radius:11px; font-size:12px; font-weight:500; white-space:nowrap; }
.hy .live { height:18px; padding:0 7px; border-radius:9px; font-size:11px; font-weight:600; background:rgba(50,215,75,.16); color:#5fe07a; display:inline-flex; align-items:center; }
.hy .row[aria-selected="true"] { color:#fff; }
.hy .row[aria-selected="true"] .sb, .hy .row[aria-selected="true"] .proto { color:rgba(255,255,255,.9); }
.hy .row[aria-selected="true"] .flag { background:rgba(255,255,255,.2); }
.hy .row[aria-selected="true"] .pill, .hy .row[aria-selected="true"] .live { background:#fff !important; }
.hy .placeholder { flex:1; display:grid; place-items:center; color:var(--t2); }
.hy .empty { display:flex; flex-direction:column; align-items:center; gap:10px; padding:56px 20px; color:var(--t2); text-align:center; }
.hy .insp { width:330px; flex:none; border-left:1px solid var(--line); overflow:auto; padding:20px; display:flex; flex-direction:column; gap:16px; }
.hy .ih { display:flex; align-items:center; gap:12px; }
.hy .ih .flag { width:44px; height:44px; border-radius:12px; font-size:13px; }
.hy .ih h2 { font-size:18px; line-height:24px; font-weight:600; margin:0; }
.hy .cta { height:40px; width:100%; border-radius:10px; border:0; display:flex; align-items:center; justify-content:center; gap:8px; font-size:14px; font-weight:600; cursor:pointer; }
.hy .warn { display:flex; gap:10px; padding:10px 12px; border-radius:10px; background:rgba(255,105,97,.12); box-shadow:inset 0 0 0 1px rgba(255,105,97,.35); color:#ffd2cf; }
.hy .gh { font-size:12px; font-weight:500; color:var(--t2); margin:0 2px 6px; }
.hy .grp { border-radius:10px; background:var(--raised); box-shadow:inset 0 0 0 1px var(--line); }
.hy .kv { display:grid; grid-template-columns:110px minmax(0,1fr); gap:12px; align-items:center; min-height:36px; padding:0 12px; }
.hy .kv + .kv { border-top:1px solid var(--line); }
.hy .kv span:first-child { color:var(--t2); }
.hy .kv span:last-child { text-align:right; font-variant-numeric:tabular-nums; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
`

type Conn = 'off' | 'connecting' | 'on'
const SPRING = { type: 'spring' as const, visualDuration: 0.35, bounce: 0.12 }
const LABEL: Record<Filter, string> = { all: 'All', working: 'Working', fastest: 'Not tested', failed: 'Failed' }

const RES: Record<Server['result'] | 'testing', { t: string; bg: string; fg: string; selFg: string }> = {
  ok: { t: 'Works', bg: 'rgba(50,215,75,.14)', fg: '#5fe07a', selFg: '#1e7a3c' },
  slow: { t: 'Slow', bg: 'rgba(255,179,64,.14)', fg: '#ffc266', selFg: '#a35c00' },
  failed: { t: 'Failed', bg: 'rgba(255,105,97,.14)', fg: '#ff8a84', selFg: '#c0392b' },
  untested: { t: 'Not tested', bg: 'rgba(255,255,255,.08)', fg: '#a1a1a8', selFg: '#3a3a3e' },
  testing: { t: 'Testing…', bg: 'rgba(76,157,255,.14)', fg: '#8cc0ff', selFg: '#0b63ce' },
}

export default function Hybrid({ servers: initial }: DirectionProps) {
  const reduce = useReducedMotion()
  const [servers, setServers] = useState(initial)
  const [filter, setFilter] = useState<Filter>('all')
  const [q, setQ] = useState('')
  const [sortDelay, setSortDelay] = useState<0 | 1 | -1>(0)
  const [sel, setSel] = useState('de-fra-01')
  const [conn, setConn] = useState<Conn>('on')
  const [liveId, setLiveId] = useState('de-fra-01')
  const [target, setTarget] = useState<string | null>(null)
  const [testing, setTesting] = useState<Set<string>>(new Set())
  const [done, setDone] = useState(0)
  const [kbMove, setKbMove] = useState(false)
  const [single, setSingle] = useState<string | null>(null)
  const testAgainRef = useRef<HTMLButtonElement>(null)
  const [view, setView] = useState('servers')
  const [wasOn, setWasOn] = useState(false)
  const [announce, setAnnounce] = useState('')
  const searchRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const ctaRef = useRef<HTMLButtonElement>(null)
  const sp = reduce || kbMove ? { duration: 0 } : SPRING

  const rows = useMemo(() => {
    const r = filter === 'fastest' ? filterServers(servers, 'all', q).filter((s) => s.result === 'untested') : filterServers(servers, filter, q)
    if (!sortDelay) return r
    return [...r].sort((a, b) => {
      if (a.real == null && b.real == null) return 0
      if (a.real == null) return 1
      if (b.real == null) return -1
      return (a.real - b.real) * sortDelay
    })
  }, [servers, filter, q, sortDelay])

  useEffect(() => {
    if (rows.length && !rows.some((r) => r.id === sel)) setSel(rows[0].id)
  }, [rows, sel])

  const shown = rows.length
  useEffect(() => {
    setAnnounce(shown === 0 ? 'No servers match' : `${shown} servers shown`)
  }, [shown, filter, q])

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        e.preventDefault()
        searchRef.current?.focus()
      }
    }
    window.addEventListener('keydown', k)
    return () => window.removeEventListener('keydown', k)
  }, [])

  const cur = servers.find((s) => s.id === sel && rows.some((r) => r.id === s.id))
  const live = servers.find((s) => s.id === liveId)
  const tgt = servers.find((s) => s.id === target)
  const on = conn === 'on'
  const busy = testing.size > 0
  const total = useRef(0)
  const wasBusy = useRef(false)
  useEffect(() => {
    if (wasBusy.current && !busy) {
      toast.success('Test finished', { description: 'Sort by Delay to see the fastest servers.' })
      setAnnounce('Test finished')
    }
    wasBusy.current = busy
  }, [busy])

  const testAll = () => {
    if (busy) return
    const ids = servers.map((s) => s.id)
    total.current = ids.length
    setAnnounce(`Testing ${ids.length} servers`)
    setDone(0)
    setTesting(new Set(ids))
    ids.forEach((id, i) => {
      setTimeout(
        () => {
          setServers((list) => list.map((s) => (s.id === id ? simulateTest(s) : s)))
          setTesting((t) => {
            const n = new Set(t)
            n.delete(id)
            return n
          })
          setDone((d) => d + 1)
        },
        250 + i * 150,
      )
    })
  }

  const connect = (id: string, opts: { fromList?: boolean } = {}) => {
    const s = servers.find((x) => x.id === id)
    if (!s || conn === 'connecting') return
    if (on && liveId === id) {
      if (opts.fromList) return
      setConn('off')
      toast('Disconnected', { description: 'Traffic now goes out directly.' })
      return
    }
    if (opts.fromList && s.result === 'failed') {
      setSel(id)
      toast.warning(`${s.name} failed its last test`, { description: 'Test it again first. "Try anyway" is in the details panel.' })
      setTimeout(() => testAgainRef.current?.focus(), 50)
      return
    }
    const prevOn = on
    const prev = liveId
    setWasOn(prevOn)
    setTarget(id)
    setConn('connecting')
    setTimeout(() => {
      setTarget(null)
      if (s.result === 'failed') {
        const back = servers.find((x) => x.id === prev)
        if (prevOn && back) {
          setConn('on')
          toast.error(`Couldn't reach ${s.name}`, { description: `Still connected through ${back.name} in ${back.city}.` })
        } else {
          setConn('off')
          toast.error(`Couldn't connect to ${s.name}`, { description: s.reason ?? 'The server did not answer.' })
        }
        return
      }
      setLiveId(id)
      setConn('on')
      toast.success(`Connected to ${s.city}`, { description: `${s.name} · ${s.real ?? '–'} ms` })
    }, 1100)
  }

  const onKey = (e: React.KeyboardEvent) => {
    const ids = rows.map((r) => r.id)
    const i = ids.indexOf(sel)
    let n = -1
    if (e.key === 'ArrowDown') n = Math.min(ids.length - 1, i + 1)
    else if (e.key === 'ArrowUp') n = Math.max(0, i - 1)
    else if (e.key === 'Home') n = 0
    else if (e.key === 'End') n = ids.length - 1
    else if (e.key === 'Enter') connect(sel, { fromList: true })
    if (n >= 0) {
      e.preventDefault()
      setKbMove(true)
      setSel(ids[n])
      listRef.current?.querySelector(`[data-id="${ids[n]}"]`)?.scrollIntoView({ block: 'nearest' })
    }
  }

  const counts: Record<Filter, number> = {
    all: servers.length,
    working: servers.filter((s) => s.result === 'ok').length,
    fastest: servers.filter((s) => s.result === 'untested').length,
    failed: servers.filter((s) => s.result === 'failed').length,
  }

  const segKey = (e: React.KeyboardEvent, f: Filter) => {
    const order: Filter[] = ['all', 'working', 'fastest', 'failed']
    const i = order.indexOf(f)
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
      e.preventDefault()
      const n = order[(i + (e.key === 'ArrowRight' ? 1 : 3)) % 4]
      setFilter(n)
      ;(e.currentTarget.parentElement?.querySelector(`[data-f="${n}"]`) as HTMLElement | null)?.focus()
    }
  }

  const statusTitle = conn === 'connecting' && tgt ? `${wasOn ? 'Switching' : 'Connecting'} to ${tgt.city}…` : on && live ? `Protected · ${live.city}` : 'Not protected'
  const statusSub = conn === 'connecting' && tgt ? (wasOn && live ? `Still protected via ${live.name}` : 'Not protected yet') : on && live ? `${live.name} · ${live.real ?? '–'} ms` : 'Traffic goes out directly'
  const protectedNow = on || (conn === 'connecting' && wasOn)

  return (
    <div className="hy dark">
      <style>{CSS}</style>
      <Toaster theme="dark" position="bottom-right" richColors />
      <aside className="side" aria-label="Sidebar">
        <div className="brand" aria-hidden="true">
          <i>
            <Power size={14} />
          </i>
          TunRay
        </div>
        <nav aria-label="Main">
          {[
            [ServerIcon, 'Servers', servers.length, true],
            [House, 'Overview', null, false],
            [Route, 'Rules', null, false],
            [Activity, 'Activity', null, false],
          ].map(([I, t, n]) => {
            const Icon = I as typeof House
            return (
              <button key={t as string} className="nav" aria-current={view === (t as string).toLowerCase() ? 'page' : undefined} onClick={() => setView((t as string).toLowerCase())}>
                <Icon />
                {t as string}
                {n != null && <span className="cnt">{n as number}</span>}
              </button>
            )
          })}
          <div className="sec">Subscriptions</div>
          {['Main subscription', 'Backup provider', 'Added by hand'].map((g) => (
            <button key={g} className="nav">
              <Link2 />
              {g}
              <span className="cnt">{servers.filter((s) => s.group === g).length}</span>
            </button>
          ))}
          <button className="nav" style={{ marginTop: 4 }}>
            <Settings />
            Settings
          </button>
        </nav>
        <div className={`conn ${protectedNow ? 'on' : ''}`}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <Switch
              checked={protectedNow}
              disabled={conn === 'connecting' || (!on && !cur)}
              onCheckedChange={() => connect(on ? liveId : sel)}
              aria-label="Connection"
              className="data-checked:bg-[#32d74b] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72] focus-visible:ring-[#4c9dff] focus-visible:border-[#4c9dff]"
            />
            <div style={{ minWidth: 0 }}>
              <div className="t">{statusTitle}</div>
              <div className="s">{statusSub}</div>
            </div>
          </div>
        </div>
      </aside>

      <main className="main">
        <header className="bar">
          <div>
            <h1>Servers</h1>
            <div className="sub">
              {servers.length} servers · {counts.working} work · {counts.failed} failed
            </div>
          </div>
          <div style={{ flex: 1 }} />
          <label className="search">
            <Search size={15} aria-hidden />
            <input
              ref={searchRef}
              value={q}
              onChange={(e) => setQ(e.target.value)}
              onKeyDown={(e) => e.key === 'Escape' && setQ('')}
              placeholder="Search servers"
              aria-label="Search servers"
            />
            <kbd aria-hidden>Ctrl F</kbd>
          </label>
          <Tooltip>
            <TooltipTrigger render={<button className="btn ghost test" onClick={testAll} aria-disabled={busy} />}>
              {busy ? <Loader2 size={15} className="animate-spin" aria-hidden /> : <Play size={15} aria-hidden />}
              {busy ? (
                <>
                  <span className="num" style={{ flex: 'none' }}>
                    {done} of {total.current}
                  </span>
                  <span className="track" aria-hidden>
                    <i style={{ width: `${total.current ? (done / total.current) * 100 : 0}%` }} />
                  </span>
                </>
              ) : (
                'Test all'
              )}
            </TooltipTrigger>
            <TooltipContent>Real delay test through Xray for every server</TooltipContent>
          </Tooltip>
          <span id="hy-test-status" className="sr-only" aria-live="polite">
            {announce}
          </span>
          <Tooltip>
            <TooltipTrigger render={<button className="btn ghost" onClick={() => toast('Paste a link or subscription URL', { description: 'Press Ctrl V anywhere in the app.' })} />}>
              <Plus size={15} aria-hidden />
              Add servers
              <kbd>Ctrl V</kbd>
            </TooltipTrigger>
            <TooltipContent>Paste links, add a subscription or import a file</TooltipContent>
          </Tooltip>
        </header>

        <div className="row2">
          <LayoutGroup id="hy-seg">
            <div className="seg" role="radiogroup" aria-label="Show servers">
              {(['all', 'working', 'fastest', 'failed'] as Filter[]).map((f) => (
                <button key={f} data-f={f} role="radio" aria-checked={filter === f} aria-label={`${LABEL[f]}, ${counts[f]} servers`} tabIndex={filter === f ? 0 : -1} onClick={() => setFilter(f)} onKeyDown={(e) => segKey(e, f)}>
                  {filter === f && <motion.span layoutId="hy-thumb" className="thumb" transition={reduce ? { duration: 0 } : SPRING} />}
                  <span className="lab">
                    {LABEL[f]}
                    <span className="n">{counts[f]}</span>
                  </span>
                </button>
              ))}
            </div>
          </LayoutGroup>
        </div>

        {view !== 'servers' ? (
          <div className="placeholder">
            <div style={{ textAlign: 'center' }}>
              <div style={{ fontSize: 15, fontWeight: 600, color: 'var(--t1)' }}>{view[0].toUpperCase() + view.slice(1)}</div>
              <div>This page is designed next. Go back to Servers to keep testing.</div>
              <button className="btn ghost" style={{ marginTop: 12 }} onClick={() => setView('servers')}>Back to Servers</button>
            </div>
          </div>
        ) : (
        <div className="body">
          <div className="listwrap">
            <div className="thead cols" aria-hidden="false">
              <span />
              <span>Server</span>
              <span>Protocol</span>
              <span style={{ justifySelf: 'end' }}>
                <button onClick={() => setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0))} aria-label={`Sort by delay: ${sortDelay === 1 ? 'fastest first' : sortDelay === -1 ? 'slowest first' : 'off'}`}>
                  Delay {sortDelay === 1 ? <ArrowUp size={12} /> : sortDelay === -1 ? <ArrowDown size={12} /> : <ChevronsUpDown size={12} />}
                </button>
              </span>
              <span style={{ justifySelf: 'end' }}>
                Status
              </span>
            </div>
            {rows.length === 0 ? (
              <div className="empty">
                <SearchX size={28} aria-hidden />
                <div>No servers match{q ? ` “${q}”` : ' this filter'}.</div>
                <button
                  className="btn ghost"
                  onClick={() => {
                    setQ('')
                    setFilter('all')
                    setTimeout(() => searchRef.current?.focus(), 0)
                  }}
                >
                  Clear search and filters
                </button>
              </div>
            ) : (
              <div
                ref={listRef}
                className="list"
                role="listbox"
                aria-label="Server list"
                tabIndex={0}
                aria-activedescendant={cur ? `hy-${cur.id}` : undefined}
                onKeyDown={onKey}
                onMouseDown={() => setKbMove(false)}
              >
                <LayoutGroup id="hy-list">
                  {rows.map((s) => {
                    const isSel = s.id === sel
                    const r = RES[testing.has(s.id) || single === s.id ? 'testing' : s.result]
                    const isLive = (on || (conn === 'connecting' && wasOn)) && liveId === s.id
                    return (
                      <motion.div
                        layout={reduce ? false : 'position'}
                        transition={sp}
                        key={s.id}
                        id={`hy-${s.id}`}
                        data-id={s.id}
                        role="option"
                        aria-selected={isSel}
                        aria-label={`${s.name}, ${s.city}, ${s.protocol}, ${s.real != null ? `${s.real} milliseconds` : 'no delay measured'}, ${r.t}${isLive ? ', connected' : ''}`}
                        className={`row cols ${isSel ? 'active' : ''}`}
                        onClick={() => {
                          setKbMove(false)
                          setSel(s.id)
                        }}
                        onDoubleClick={() => connect(s.id, { fromList: true })}
                      >
                        <span className="bgh" />
                        {isSel && <motion.span layoutId="hy-sel" className="sel" transition={sp} />}
                        <span className="flag" aria-hidden>
                          {s.code}
                        </span>
                        <span style={{ minWidth: 0, paddingRight: 8 }} aria-hidden>
                          <div className="nm">
                            <span style={{ overflow: 'hidden', textOverflow: 'ellipsis' }}>{s.name}</span>
                            {isLive && (
                              <span className="live" style={isSel ? { color: '#1e7a3c' } : undefined}>
                                Live
                              </span>
                            )}
                          </div>
                          <div className="sb">
                            {s.city} · {s.group}
                          </div>
                        </span>
                        <span className="proto" aria-hidden>
                          {s.protocol} · {s.security === 'REALITY' ? 'REALITY' : s.transport}
                        </span>
                        <span className="ms" aria-hidden style={{ color: isSel ? '#fff' : s.real == null ? 'var(--t3)' : s.real < 300 ? 'var(--t1)' : '#ffc266' }}>
                          {testing.has(s.id) || single === s.id ? '…' : s.real != null ? `${s.real} ms` : '—'}
                        </span>
                        <span className="pill" aria-hidden style={{ background: r.bg, color: isSel ? r.selFg : r.fg }}>
                          {r.t}
                        </span>
                      </motion.div>
                    )
                  })}
                </LayoutGroup>
              </div>
            )}
          </div>

          <aside className="insp" aria-label="Server details">
            <AnimatePresence mode="wait" initial={false}>
              {cur ? (
                <motion.div key={cur.id} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: reduce ? 0 : 0.12 }} style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                  <div className="ih">
                    <span className="flag" aria-hidden>
                      {cur.code}
                    </span>
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <h2>{cur.name}</h2>
                      <div className="sb">
                        {cur.city}, {cur.country}
                      </div>
                    </div>
                    <span className="pill" style={{ background: RES[cur.result].bg, color: RES[cur.result].fg }}>
                      {RES[cur.result].t}
                    </span>
                  </div>

                  {cur.result === 'failed' && (
                    <div className="warn" role="note">
                      <AlertTriangle size={16} style={{ flex: 'none', marginTop: 1 }} aria-hidden />
                      <span>{(cur.reason ?? 'The last test failed').replace(/\.$/, '')}. Update the subscription or test again before connecting.</span>
                    </div>
                  )}

                  {cur.result === 'failed' && !(on && liveId === cur.id) && (
                    <button
                      className="cta"
                      style={{ background: 'var(--accent)', color: '#fff' }}
                      ref={testAgainRef}
                      aria-disabled={single === cur.id || testing.has(cur.id)}
                      onClick={() => {
                        if (single || testing.has(cur.id)) return
                        const id = cur.id
                        setSingle(id)
                        setAnnounce(`Testing ${cur.name}`)
                        setTimeout(() => {
                          const before = servers.find((s) => s.id === id)
                          const next = before ? simulateTest(before) : undefined
                          setServers((list) => list.map((s) => (s.id === id && next ? next : s)))
                          setSingle(null)
                          const msg = next?.result === 'failed' ? `${next.name} still fails` : `${next?.name} works now, ${next?.real} ms`
                          if (next?.result === 'failed') toast.error(msg, { description: next.reason })
                          else toast.success(msg)
                          setAnnounce(msg)
                        }, 900)
                      }}
                    >
                      {single === cur.id ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Play size={16} aria-hidden />}
                      {single === cur.id ? 'Testing…' : 'Test again'}
                    </button>
                  )}
                  <motion.button
                    ref={ctaRef}
                    whileTap={reduce ? undefined : { scale: 0.98 }}
                    transition={SPRING}
                    className="cta"
                    onClick={() => connect(cur.id)}
                    aria-disabled={conn === 'connecting'}
                    style={
                      on && liveId === cur.id
                        ? { background: 'rgba(255,255,255,.1)', color: 'var(--t1)' }
                        : cur.result === 'failed'
                          ? { background: 'rgba(255,255,255,.08)', color: 'var(--t1)', boxShadow: 'inset 0 0 0 1px var(--line2)' }
                          : { background: 'var(--accent)', color: '#fff' }
                    }
                  >
                    {conn === 'connecting' && target === cur.id ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Power size={16} aria-hidden />}
                    {on && liveId === cur.id ? 'Disconnect' : conn === 'connecting' && target === cur.id ? 'Connecting…' : cur.result === 'failed' ? 'Try anyway' : on ? `Switch to ${cur.city}` : 'Connect'}
                  </motion.button>

                  <div>
                    <div className="gh">Performance</div>
                    <div className="grp">
                      <div className="kv"><span>Delay</span><span>{cur.real != null ? `${cur.real} ms` : '—'}</span></div>
                      <div className="kv"><span>Ping</span><span>{cur.ping != null ? `${cur.ping} ms` : '—'}</span></div>
                      <div className="kv"><span>Speed</span><span>{cur.speed != null ? `${cur.speed} MB/s` : '—'}</span></div>
                    </div>
                  </div>
                  <div>
                    <div className="gh">Configuration</div>
                    <div className="grp">
                      <div className="kv"><span>Protocol</span><span>{cur.protocol}</span></div>
                      <div className="kv"><span>Transport</span><span>{cur.transport}</span></div>
                      <div className="kv"><span>Security</span><span>{cur.security}</span></div>
                      <div className="kv"><span>SNI</span><span>{cur.sni}</span></div>
                      <div className="kv"><span>Port</span><span>{cur.port}</span></div>
                      <div className="kv"><span>Group</span><span>{cur.group}</span></div>
                    </div>
                  </div>
                </motion.div>
              ) : (
                <motion.div key="none" className="empty" initial={{ opacity: 0 }} animate={{ opacity: 1 }}>
                  No server selected.
                </motion.div>
              )}
            </AnimatePresence>
          </aside>
        </div>
        )}
      </main>
    </div>
  )
}
