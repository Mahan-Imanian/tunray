import { Suspense, lazy, useEffect, useMemo, useRef, useState } from 'react'
import { AnimatePresence, LayoutGroup, motion, useReducedMotion } from 'motion/react'
import { Toaster, toast } from 'sonner'
import { Activity as ActivityIcon, AlertTriangle, ArrowDown, ArrowUp, ChevronsUpDown, ClipboardPaste, Database, Globe, LayoutDashboard, Link2, Loader2, Play, Plus, Power, Route, ScrollText, Search, SearchX, Server as ServerIcon, Settings2, Square, Trash2 } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { CSS } from './style'
import { RES, SLOW_MS, ago, toRow, type Row } from './rows'
import { useEngine } from './useEngine'
import { useVirtualizer } from '@tanstack/react-virtual'
import { mark } from './backend'
import type { Page, PageCtx } from './pages/common'

const Overview = lazy(() => import('./pages/Overview'))
const RulesPage = lazy(() => import('./pages/Rules'))
const ActivityPage = lazy(() => import('./pages/Activity'))
const LogsPage = lazy(() => import('./pages/Logs'))
const SettingsPage = lazy(() => import('./pages/Settings'))
const PAGES: Page[] = ['overview', 'servers', 'rules', 'activity', 'logs', 'settings']
import type { Conflict, ImportSource, ImportSummary } from './types'

type Filter = 'all' | 'working' | 'untested' | 'failed'
const SPRING = { type: 'spring' as const, visualDuration: 0.35, bounce: 0.12 }
const LABEL: Record<Filter, string> = { all: 'All', working: 'Working', untested: 'Not tested', failed: 'Failed' }
const BIG_LIST = 300
const ROW_H = 52

function sourceFor(text: string): ImportSource {
  const t = text.trim()
  return /^https?:\/\/\S+$/i.test(t) ? { from: 'url', url: t } : { from: 'text', text: t }
}

export default function VpnApp() {
  const reduce = useReducedMotion()
  const { snap, link, error, call, onFinishRef, kind, activity, logs, clearActivity, clearLogs } = useEngine()
  const [page, setPage] = useState<Page>('servers')
  const servers = useMemo(() => (snap?.servers ?? []).map(toRow), [snap?.servers])
  const conn = snap?.conn
  const phase = conn?.phase ?? 'off'
  const on = phase === 'on'
  const liveId = conn?.live_id ?? null
  const target = conn?.target_id ?? null
  const testingNow = snap?.testing ?? null
  const busy = testingNow != null

  const marked = useRef(false)
  useEffect(() => {
    if (snap && !marked.current) {
      marked.current = true
      mark('servers')
    }
  }, [snap])

  const [filter, setFilter] = useState<Filter>('all')
  const [groupPick, setGroup] = useState<string | null>(null)
  const [q, setQ] = useState('')
  const [sortDelay, setSortDelay] = useState<0 | 1 | -1>(0)
  const [selPick, setSel] = useState<string | null>(null)
  const [kbMove, setKbMove] = useState(false)
  const [single, setSingle] = useState<string | null>(null)
  const [pending, setPending] = useState<Set<string>>(new Set())
  const [announce, setAnnounce] = useState('')
  const [addOpen, setAddOpen] = useState(false)
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null)
  const testAgainRef = useRef<HTMLButtonElement>(null)
  const searchRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const sp = reduce || kbMove ? { duration: 0 } : SPRING

  const groups = useMemo(() => {
    const m = new Map<string, number>()
    for (const s of servers) m.set(s.group, (m.get(s.group) ?? 0) + 1)
    return [...m.entries()]
  }, [servers])

  const group = groupPick && groups.some(([g]) => g === groupPick) ? groupPick : null
  const inGroup = useMemo(() => (group ? servers.filter((s) => s.group === group) : servers), [servers, group])

  const rows = useMemo(() => {
    const needle = q.trim().toLowerCase()
    let r = inGroup.filter((s) => {
      if (filter === 'working' && !(s.result === 'ok' || s.result === 'slow')) return false
      if (filter === 'untested' && s.result !== 'untested') return false
      if (filter === 'failed' && !(s.result === 'failed' || s.result === 'unsupported')) return false
      if (!needle) return true
      return `${s.name} ${s.group} ${s.protocol} ${s.transport} ${s.security}`.toLowerCase().includes(needle)
    })
    if (sortDelay) {
      r = [...r].sort((a, b) => {
        if (a.delay == null && b.delay == null) return 0
        if (a.delay == null) return 1
        if (b.delay == null) return -1
        return (a.delay - b.delay) * sortDelay
      })
    }
    return r
  }, [inGroup, filter, q, sortDelay])

  const sel = rows.some((r) => r.id === selPick) ? selPick : (rows[0]?.id ?? null)
  const shownMsg = rows.length === 0 ? 'No servers match' : `${rows.length} servers shown`

  useEffect(() => {
    onFinishRef.current = (e) => {
      setPending(new Set())
      const one = single
      setSingle(null)
      if (e.cancelled) {
        toast('Test stopped', { description: `${e.ok} of ${e.total} answered before you stopped it.` })
        return
      }
      if (one && e.total === 1) {
        const s = snap?.servers.find((x) => x.id === one)
        const msg = e.ok ? `${s?.name ?? 'Server'} works` : `${s?.name ?? 'Server'} still fails`
        if (e.ok) toast.success(msg)
        else toast.error(msg)
        setAnnounce(msg)
        return
      }
      toast.success(`Test finished: ${e.ok} of ${e.total} work`, { description: e.ok ? 'Sort by Delay to see the fastest.' : 'Check the subscription or try again later.' })
      setAnnounce(`Test finished, ${e.ok} of ${e.total} work`)
    }
  }, [onFinishRef, single, snap?.servers])

  const runImport = async (source: ImportSource) => {
    const id = toast.loading(source.from === 'url' ? 'Updating subscription…' : source.from === 'v2rayn' ? 'Reading v2rayN…' : 'Adding servers…')
    try {
      const r = await call<ImportSummary>({ type: 'import', source }, { quiet: true })
      const bits = [r.duplicates ? `${r.duplicates} already in the list` : '', r.skipped.length ? `${r.skipped.length} skipped` : ''].filter(Boolean).join(', ')
      if (r.added === 0 && r.skipped.length && !r.duplicates) toast.error('Nothing was added', { id, description: r.skipped[0] })
      else toast.success(r.added ? `Added ${r.added} server${r.added === 1 ? '' : 's'}` : 'Your list is up to date', { id, description: bits || undefined })
      return true
    } catch (e) {
      toast.error("Couldn't add servers", { id, description: String(e) })
      return false
    }
  }

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return
      const n = Number(e.key)
      if (n >= 1 && n <= PAGES.length) {
        e.preventDefault()
        setPage(PAGES[n - 1])
      } else if (e.key.toLowerCase() === 'f' && page === 'servers') {
        e.preventDefault()
        searchRef.current?.focus()
      }
    }
    const paste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement | null
      if (el && (el.closest('input, textarea, [contenteditable="true"]') || addOpen)) return
      const text = e.clipboardData?.getData('text') ?? ''
      if (!text.trim()) return
      e.preventDefault()
      void runImport(sourceFor(text))
    }
    window.addEventListener('keydown', k)
    window.addEventListener('paste', paste)
    return () => {
      window.removeEventListener('keydown', k)
      window.removeEventListener('paste', paste)
    }
  })

  const testIds = (ids: string[] | null) => {
    if (busy) return
    const list = ids ?? inGroup.map((s) => s.id)
    if (!list.length) return
    setPending(new Set(list))
    setAnnounce(`Testing ${list.length} server${list.length === 1 ? '' : 's'}`)
    call({ type: 'test', ids: group || ids ? list : null, kind: 'real', concurrency: null }).catch(() => setPending(new Set()))
  }

  const stopTest = () => void call({ type: 'cancel_test' }).catch(() => {})

  const connect = (id: string, opts: { fromList?: boolean } = {}) => {
    const s = servers.find((x) => x.id === id)
    if (!s || phase === 'connecting') return
    if (on && liveId === id) {
      if (opts.fromList) return
      void call({ type: 'disconnect' }).catch(() => {})
      return
    }
    if (opts.fromList && (s.result === 'failed' || s.result === 'unsupported')) {
      setSel(id)
      toast.warning(`${s.name} failed its last test`, { description: 'Test it again first. "Try anyway" is in the details panel.' })
      setTimeout(() => testAgainRef.current?.focus(), 50)
      return
    }
    void call({ type: 'connect', id }).catch(() => {})
  }

  const remove = (id: string) => {
    if (confirmRemove !== id) {
      setConfirmRemove(id)
      setTimeout(() => setConfirmRemove((c) => (c === id ? null : c)), 4000)
      return
    }
    setConfirmRemove(null)
    const s = servers.find((x) => x.id === id)
    void call({ type: 'remove', ids: [id] }).then(() => toast(`Removed ${s?.name ?? 'server'}`))
  }

  const onKey = (e: React.KeyboardEvent) => {
    const ids = rows.map((r) => r.id)
    const i = sel ? ids.indexOf(sel) : -1
    let n = -1
    if (e.key === 'ArrowDown') n = Math.min(ids.length - 1, i + 1)
    else if (e.key === 'ArrowUp') n = Math.max(0, i - 1)
    else if (e.key === 'Home') n = 0
    else if (e.key === 'End') n = ids.length - 1
    else if (e.key === 'Enter' && sel) connect(sel, { fromList: true })
    if (n >= 0) {
      e.preventDefault()
      setKbMove(true)
      setSel(ids[n])
      if (big) virtual.scrollToIndex(n, { align: 'auto' })
      else listRef.current?.querySelector(`[data-id="${ids[n]}"]`)?.scrollIntoView({ block: 'nearest' })
    }
  }

  const counts: Record<Filter, number> = {
    all: inGroup.length,
    working: inGroup.filter((s) => s.result === 'ok' || s.result === 'slow').length,
    untested: inGroup.filter((s) => s.result === 'untested').length,
    failed: inGroup.filter((s) => s.result === 'failed' || s.result === 'unsupported').length,
  }

  const segKey = (e: React.KeyboardEvent, f: Filter) => {
    const order: Filter[] = ['all', 'working', 'untested', 'failed']
    const i = order.indexOf(f)
    if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
      e.preventDefault()
      const n = order[(i + (e.key === 'ArrowRight' ? 1 : 3)) % 4]
      setFilter(n)
      ;(e.currentTarget.parentElement?.querySelector(`[data-f="${n}"]`) as HTMLElement | null)?.focus()
    }
  }

  const cur = rows.find((s) => s.id === sel)
  const live = servers.find((s) => s.id === liveId)
  const tgt = servers.find((s) => s.id === target)
  const switching = phase === 'connecting' && live != null
  const protectedNow = on || switching
  const isTesting = (id: string) => single === id || (busy && pending.has(id) && !snap?.servers.find((s) => s.id === id && s.tested_at && s.tested_at > (testingNow?.started_at ?? 0)))


  // Small lists animate reordering; large ones are virtualized so 10,000 servers stay smooth.
  const big = rows.length > BIG_LIST
  // TanStack Virtual is fine without the React Compiler, which this app does not use.
  // oxlint-disable-next-line react/incompatible-library
  const virtual = useVirtualizer({ count: big ? rows.length : 0, getScrollElement: () => listRef.current, estimateSize: () => ROW_H, overscan: 8 })
  const renderRow = (s: Row, style?: React.CSSProperties) => {
    const isSel = s.id === sel
    const t = isTesting(s.id)
    const r = RES[t ? 'testing' : s.result]
    const isLive = protectedNow && liveId === s.id
    const Tag = big ? 'div' : motion.div
    const anim = big ? {} : { layout: reduce ? false : ('position' as const), transition: sp }
    return (
      <Tag
        {...anim}
        key={s.id}
        id={`hy-${s.id}`}
        data-id={s.id}
        role="option"
        aria-selected={isSel}
        aria-label={`${s.name}, ${s.protocol} ${s.transport}, ${s.delay != null ? `${s.delay} milliseconds` : 'no delay measured'}, ${r.t}${isLive ? ', connected' : ''}`}
        className={`row cols ${isSel ? 'active' : ''}`}
        style={style}
        onClick={() => {
          setKbMove(false)
          setSel(s.id)
        }}
        onDoubleClick={() => connect(s.id, { fromList: true })}
      >
        <span className="bgh" />
        {isSel && (big ? <span className="sel" /> : <motion.span layoutId="hy-sel" className="sel" transition={sp} />)}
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
          <div className="sb">{s.group}</div>
        </span>
        <span className="proto" aria-hidden>
          {s.protocol} · {s.security === 'REALITY' ? `REALITY ${s.transport}` : s.transport}
        </span>
        <span className="ms" aria-hidden style={{ color: isSel ? '#fff' : s.delay == null ? 'var(--t3)' : s.delay < SLOW_MS ? 'var(--t1)' : '#ffc266' }}>
          {t ? '…' : s.delay != null ? `${s.delay} ms` : '—'}
        </span>
        <span className="pill" aria-hidden style={{ background: r.bg, color: isSel ? r.selFg : r.fg }}>
          {r.t}
        </span>
      </Tag>
    )
  }

  const reopening = switching && tgt?.id === live?.id
  const statusTitle = reopening ? 'Applying system proxy…' : phase === 'connecting' && tgt ? `${switching ? 'Switching' : 'Connecting'} to ${tgt.name}…` : on && live ? 'Protected' : 'Not protected'
  const statusSub =
    phase === 'connecting' && tgt ? (switching && live ? `Still protected via ${live.name}` : 'Checking the server answers…') : on && live ? `${live.name} · ${conn?.verified_ms ?? live.delay ?? '–'} ms` : 'Traffic goes out directly'

  const conflicts = snap?.conflicts ?? []
  const errorCount = useMemo(() => logs.filter((l) => l.level === 'error').length, [logs])
  const engineDown = !link.connected || error != null || (snap != null && !snap.core.verified)
  const ctx: PageCtx = {
    snap,
    servers,
    activity,
    logs,
    call,
    go: setPage,
    connect: (id) => connect(id),
    disconnect: () => void call({ type: 'disconnect' }).catch(() => {}),
    testAll: () => testIds(null),
    clearActivity,
    clearLogs,
    engineDown,
  }
  const engineMsg = error ?? (snap && !snap.core.verified ? `The Xray engine failed its integrity check. ${snap.core.error ?? ''}` : link.error ?? 'Starting the engine…')

  return (
    <div className="hy dark">
      <style>{CSS}</style>
      <Toaster theme="dark" position="bottom-right" richColors />
      <aside className="side" aria-label="Sidebar">
        <div className="brand" aria-hidden="true">
          <i>
            <Power size={14} />
          </i>
          vpn-app
          {kind === 'demo' && <span className="demo">Demo data</span>}
        </div>
        <nav aria-label="Main">
          <button className="nav" aria-current={page === 'overview' ? 'page' : undefined} onClick={() => setPage('overview')}>
            <LayoutDashboard />
            Overview
          </button>
          <button className="nav" aria-current={page === 'servers' && group == null ? 'page' : undefined} onClick={() => (setPage('servers'), setGroup(null))}>
            <ServerIcon />
            Servers
            <span className="cnt">{servers.length}</span>
          </button>
          {groups.map(([g, n]) => (
            <button key={g} className="nav sub" aria-current={page === 'servers' && group === g ? 'page' : undefined} onClick={() => (setPage('servers'), setGroup(g))}>
              <Link2 />
              <span className="gname">{g}</span>
              <span className="cnt">{n}</span>
            </button>
          ))}
          <button className="nav" aria-current={page === 'rules' ? 'page' : undefined} onClick={() => setPage('rules')}>
            <Route />
            Rules
            {(snap?.rule_count ?? 0) > 0 && snap?.routing_mode !== 'global' && <span className="cnt">{snap?.rule_count}</span>}
            {snap?.routing_mode === 'global' && <span className="cnt">Global</span>}
          </button>
          <button className="nav" aria-current={page === 'activity' ? 'page' : undefined} onClick={() => setPage('activity')}>
            <ActivityIcon />
            Activity
            {activity.size > 0 && <span className="cnt">{activity.size}</span>}
          </button>
          <button className="nav" aria-current={page === 'logs' ? 'page' : undefined} onClick={() => setPage('logs')}>
            <ScrollText />
            Logs
            {errorCount > 0 && <span className="cnt err" aria-label={`${errorCount} errors`}>{errorCount}</span>}
          </button>
          <button className="nav" aria-current={page === 'settings' ? 'page' : undefined} onClick={() => setPage('settings')} style={{ marginTop: 'auto' }}>
            <Settings2 />
            Settings
          </button>
        </nav>
        <div className={`conn ${protectedNow ? 'on' : ''}`}>
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <Switch
              checked={protectedNow}
              disabled={phase === 'connecting' || (!on && !cur) || engineDown}
              onCheckedChange={() => (on && liveId ? connect(liveId) : cur && connect(cur.id))}
              aria-label="Connection"
              className="data-checked:bg-[#32d74b] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72] focus-visible:ring-[#4c9dff] focus-visible:border-[#4c9dff]"
            />
            <div style={{ minWidth: 0 }} aria-live="polite">
              <div className="t">{statusTitle}</div>
              <div className="s">{statusSub}</div>
            </div>
          </div>
          <label className="sysp">
            <span>
              <span className="sl">System proxy</span>
              <span className="sd">{!conn?.system_proxy ? 'Only apps you point at it use it' : protectedNow ? 'Apps that follow Windows settings use it' : 'Turns on when you connect'}</span>
            </span>
            <Switch
              checked={conn?.system_proxy ?? false}
              disabled={engineDown || phase === 'connecting'}
              onCheckedChange={(v) => void call({ type: 'set_system_proxy', enabled: v }).catch(() => {})}
              aria-label="Use as Windows system proxy"
              className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]"
            />
          </label>
          {conflicts.length > 0 && (
            <Tooltip>
              <TooltipTrigger render={<div className="heads" tabIndex={0} />}>
                <AlertTriangle size={13} aria-hidden />
                <span>{conflictLabel(conflicts.find((c) => c.kind === 'vpn_adapter') ?? conflicts[0])}</span>
              </TooltipTrigger>
              <TooltipContent className="max-w-[320px]">
                {conflicts.map((c) => (
                  <p key={c.kind + c.name} style={{ margin: '2px 0' }}>
                    {c.detail}
                  </p>
                ))}
              </TooltipContent>
            </Tooltip>
          )}
        </div>
      </aside>

      <main className="main">
        {engineDown && (
          <div className="banner" role="status">
            {link.connected && !error ? <AlertTriangle size={15} aria-hidden /> : <Loader2 size={15} className="animate-spin" aria-hidden />}
            <span>{engineMsg}</span>
          </div>
        )}
        {page !== 'servers' ? (
          <Suspense fallback={<div className="pg" />}>
            {page === 'overview' && <Overview ctx={ctx} />}
            {page === 'rules' && <RulesPage ctx={ctx} />}
            {page === 'activity' && <ActivityPage ctx={ctx} />}
            {page === 'logs' && <LogsPage ctx={ctx} />}
            {page === 'settings' && <SettingsPage ctx={ctx} />}
          </Suspense>
        ) : (
        <>
        <header className="bar">
          <div>
            <h1>{group ?? 'Servers'}</h1>
            <div className="sub">
              {inGroup.length} servers · {counts.working} work · {counts.failed} failed
            </div>
          </div>
          <div style={{ flex: 1 }} />
          <label className="search">
            <Search size={15} aria-hidden />
            <input ref={searchRef} value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder="Search servers" aria-label="Search servers" />
            <kbd aria-hidden>Ctrl F</kbd>
          </label>
          <Tooltip>
            <TooltipTrigger
              render={<button className="btn ghost test" onClick={() => (busy ? stopTest() : testIds(null))} aria-disabled={engineDown || inGroup.length === 0} aria-describedby="hy-test-status" />}
            >
              {busy ? <Square size={13} aria-hidden /> : <Play size={15} aria-hidden />}
              {busy && testingNow ? (
                <>
                  <span className="num" style={{ flex: 'none' }}>
                    {testingNow.done} of {testingNow.total}
                  </span>
                  <span className="track" aria-hidden>
                    <i style={{ width: `${testingNow.total ? (testingNow.done / testingNow.total) * 100 : 0}%` }} />
                  </span>
                </>
              ) : (
                <>Test {group ? 'group' : 'all'}</>
              )}
            </TooltipTrigger>
            <TooltipContent>{busy ? 'Stop the test' : 'Real delay test through Xray for every server shown'}</TooltipContent>
          </Tooltip>
          <span id="hy-test-status" className="sr-only" aria-live="polite">
            {announce}
          </span>
          <span className="sr-only" aria-live="polite">
            {shownMsg}
          </span>
          <Tooltip>
            <TooltipTrigger render={<button className="btn ghost" onClick={() => setAddOpen(true)} aria-disabled={engineDown} />}>
              <Plus size={15} aria-hidden />
              Add servers
              <kbd>Ctrl V</kbd>
            </TooltipTrigger>
            <TooltipContent>Paste links, add a subscription or import from v2rayN</TooltipContent>
          </Tooltip>
        </header>

        {servers.length === 0 && snap ? (
          <Onboarding onPick={() => setAddOpen(true)} onV2rayn={() => void runImport({ from: 'v2rayn', path: null })} />
        ) : (
          <>
            <div className="row2">
              <LayoutGroup id="hy-seg">
                <div className="seg" role="radiogroup" aria-label="Show servers">
                  {(['all', 'working', 'untested', 'failed'] as Filter[]).map((f) => (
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

            <div className="body">
              <div className="listwrap">
                <div className="thead cols">
                  <span />
                  <span>Server</span>
                  <span>Protocol</span>
                  <span style={{ justifySelf: 'end' }}>
                    <button onClick={() => setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0))} aria-label={`Sort by delay: ${sortDelay === 1 ? 'fastest first' : sortDelay === -1 ? 'slowest first' : 'off'}`}>
                      Delay {sortDelay === 1 ? <ArrowUp size={12} /> : sortDelay === -1 ? <ArrowDown size={12} /> : <ChevronsUpDown size={12} />}
                    </button>
                  </span>
                  <span style={{ justifySelf: 'end' }}>Status</span>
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
                  <div ref={listRef} className="list" role="listbox" aria-label="Server list" tabIndex={0} aria-activedescendant={cur ? `hy-${cur.id}` : undefined} onKeyDown={onKey} onMouseDown={() => setKbMove(false)}>
                    {big ? (
                      <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
                        {virtual.getVirtualItems().map((v) => renderRow(rows[v.index], { position: 'absolute', top: 0, left: 0, right: 0, transform: `translateY(${v.start}px)` }))}
                      </div>
                    ) : (
                      <LayoutGroup id="hy-list">{rows.map((s) => renderRow(s))}</LayoutGroup>
                    )}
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
                          <div className="sb">{cur.group}</div>
                        </div>
                        <span className="pill" style={{ background: RES[cur.result].bg, color: RES[cur.result].fg }}>
                          {RES[cur.result].t}
                        </span>
                      </div>

                      {cur.reason && (
                        <div className="warn" role="note">
                          <AlertTriangle size={16} style={{ flex: 'none', marginTop: 1 }} aria-hidden />
                          <span>{cur.reason.replace(/\.$/, '')}.{cur.result === 'failed' ? ' Update the subscription or test again before connecting.' : ''}</span>
                        </div>
                      )}

                      {(cur.result === 'failed' || cur.result === 'untested') && !(on && liveId === cur.id) && (
                        <button
                          className="cta"
                          style={{ background: cur.result === 'failed' ? 'var(--accent)' : 'rgba(255,255,255,.08)', color: cur.result === 'failed' ? '#fff' : 'var(--t1)' }}
                          ref={testAgainRef}
                          aria-disabled={busy || engineDown}
                          onClick={() => {
                            if (busy || engineDown) return
                            setSingle(cur.id)
                            testIds([cur.id])
                          }}
                        >
                          {single === cur.id ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Play size={16} aria-hidden />}
                          {single === cur.id ? 'Testing…' : cur.result === 'failed' ? 'Test again' : 'Test this server'}
                        </button>
                      )}
                      <motion.button
                        whileTap={reduce ? undefined : { scale: 0.98 }}
                        transition={SPRING}
                        className="cta"
                        onClick={() => connect(cur.id)}
                        aria-disabled={phase === 'connecting' || engineDown || cur.result === 'unsupported'}
                        style={
                          on && liveId === cur.id
                            ? { background: 'rgba(255,255,255,.1)', color: 'var(--t1)' }
                            : cur.result === 'failed' || cur.result === 'unsupported'
                              ? { background: 'rgba(255,255,255,.08)', color: 'var(--t1)', boxShadow: 'inset 0 0 0 1px var(--line2)' }
                              : { background: 'var(--accent)', color: '#fff' }
                        }
                      >
                        {phase === 'connecting' && target === cur.id ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Power size={16} aria-hidden />}
                        {on && liveId === cur.id ? 'Disconnect' : phase === 'connecting' && target === cur.id ? 'Connecting…' : cur.result === 'failed' ? 'Try anyway' : on ? `Switch to ${cur.name}` : 'Connect'}
                      </motion.button>

                      <div>
                        <div className="gh">Performance</div>
                        <div className="grp">
                          <div className="kv"><span>Delay</span><span>{cur.delay != null ? `${cur.delay} ms` : '—'}</span></div>
                          <div className="kv"><span>TCP ping</span><span>{cur.pingMs != null ? `${cur.pingMs} ms` : '—'}</span></div>
                          <div className="kv"><span>Last tested</span><span>{ago(cur.tested_at)}</span></div>
                        </div>
                      </div>
                      <div>
                        <div className="gh">Configuration</div>
                        <div className="grp">
                          <div className="kv"><span>Protocol</span><span>{cur.protocol}</span></div>
                          <div className="kv"><span>Transport</span><span>{cur.transport}</span></div>
                          <div className="kv"><span>Security</span><span>{cur.security === 'none' ? 'None' : cur.security}</span></div>
                          <div className="kv"><span>Port</span><span>{cur.port}</span></div>
                          <div className="kv"><span>Group</span><span>{cur.group}</span></div>
                        </div>
                      </div>
                      {!(liveId === cur.id && protectedNow) && (
                        <button className="btn ghost danger" onClick={() => remove(cur.id)}>
                          <Trash2 size={14} aria-hidden />
                          {confirmRemove === cur.id ? 'Click again to remove' : 'Remove server'}
                        </button>
                      )}
                    </motion.div>
                  ) : (
                    <motion.div key="none" className="empty" initial={{ opacity: 0 }} animate={{ opacity: 1 }}>
                      No server selected.
                    </motion.div>
                  )}
                </AnimatePresence>
              </aside>
            </div>
          </>
        )}
        </>
        )}
      </main>
      <AddDialog open={addOpen} onOpenChange={setAddOpen} onImport={runImport} demo={kind === 'demo'} />
    </div>
  )
}

function conflictLabel(c: Conflict) {
  if (c.kind === 'vpn_adapter') return 'Another VPN is active'
  if (c.kind === 'proxy_app') return `${c.name} is also running`
  return 'Another app set a Windows proxy'
}

function Onboarding({ onPick, onV2rayn }: { onPick: () => void; onV2rayn: () => void }) {
  return (
    <div className="onb">
      <h2>Add your servers</h2>
      <p>This app connects through servers you bring. Paste share links or a subscription URL, or bring over what you already use in v2rayN.</p>
      <div className="onb-grid">
        <button className="onb-card" onClick={onPick}>
          <ClipboardPaste size={20} aria-hidden />
          <span className="t">Paste links</span>
          <span className="d">vless://, vmess://, trojan://, ss://. Or press Ctrl V anywhere.</span>
        </button>
        <button className="onb-card" onClick={onPick}>
          <Globe size={20} aria-hidden />
          <span className="t">Subscription URL</span>
          <span className="d">An https:// link from your provider. Updates keep your test results.</span>
        </button>
        <button className="onb-card" onClick={onV2rayn}>
          <Database size={20} aria-hidden />
          <span className="t">Import from v2rayN</span>
          <span className="d">Reads your v2rayN servers and groups. v2rayN itself is left untouched.</span>
        </button>
      </div>
    </div>
  )
}

function AddDialog({ open, onOpenChange, onImport, demo }: { open: boolean; onOpenChange: (v: boolean) => void; onImport: (s: ImportSource) => Promise<boolean>; demo: boolean }) {
  const [text, setText] = useState('')
  const [busy, setBusy] = useState(false)
  const src = text.trim() ? sourceFor(text) : null
  const submit = async (s: ImportSource) => {
    setBusy(true)
    const ok = await onImport(s)
    setBusy(false)
    if (ok) {
      setText('')
      onOpenChange(false)
    }
  }
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="hy-dlg dark sm:max-w-[520px]">
        <DialogTitle>Add servers</DialogTitle>
        <DialogDescription>Paste one or more share links, a base64 subscription, or a subscription URL.</DialogDescription>
        <textarea
          autoFocus
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && src) void submit(src)
          }}
          placeholder={'vless://…\nhttps://provider.example/sub'}
          aria-label="Links or subscription URL"
          rows={6}
          spellCheck={false}
        />
        <div className="dlg-foot">
          <button className="btn ghost" onClick={() => void submit({ from: 'v2rayn', path: null })} aria-disabled={busy} title={demo ? 'Works in the desktop app' : undefined}>
            <Database size={14} aria-hidden />
            Import from v2rayN
          </button>
          <div style={{ flex: 1 }} />
          <button className="btn primary" disabled={!src || busy} onClick={() => src && void submit(src)}>
            {busy && <Loader2 size={14} className="animate-spin" aria-hidden />}
            {src?.from === 'url' ? 'Add subscription' : 'Add'}
            <kbd>Ctrl Enter</kbd>
          </button>
        </div>
      </DialogContent>
    </Dialog>
  )
}
