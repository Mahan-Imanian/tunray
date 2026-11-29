import { Suspense, lazy, useEffect, useMemo, useRef, useState } from 'react'
import { motion } from 'motion/react'
import { Toaster, toast } from 'sonner'
import { Activity as ActivityIcon, AlertTriangle, ArrowDown, ArrowUp, ChevronsUpDown, ClipboardPaste, Database, Globe, LayoutDashboard, Link2, Loader2, Play, Plus, Power, Route, ScrollText, Search, SearchX, Server as ServerIcon, Settings2, Square, Trash2, X, Pencil, QrCode, RefreshCw, Rss } from 'lucide-react'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { CSS } from './style'
import { RES, ago, toRow, type Row } from './rows'
import { useEngine } from './useEngine'
import { useVirtualizer } from '@tanstack/react-virtual'
import { mark } from './backend'
import { ConnModule } from './ConnModule'
import { Palette } from './Palette'
import { Signal, Tabs } from './controls'
import { getLang, ms, t, useLang } from './i18n'
import { updateSubs } from './subsActions'
import { Fit } from './Fit'
import { ServerMenu } from './ServerMenu'
import { ContextMenu, ContextMenuTrigger } from '@/components/ui/context-menu'
import logo from '../assets/tunray.png'
import { modeOf, type Page, type PageCtx } from './pages/common'

const Overview = lazy(() => import('./pages/Overview'))
const RulesPage = lazy(() => import('./pages/Rules'))
const ActivityPage = lazy(() => import('./pages/Activity'))
const LogsPage = lazy(() => import('./pages/Logs'))
const SettingsPage = lazy(() => import('./pages/Settings'))
const PAGES: Page[] = ['overview', 'servers', 'rules', 'activity', 'logs', 'settings']
import type { DetectedApp, ImportSource, ImportSummary, Mode, Request } from './types'

type Filter = 'all' | 'working' | 'untested' | 'failed'
const SPRING = { type: 'spring' as const, visualDuration: 0.35, bounce: 0.12 }
const LABEL: Record<Filter, string> = {
  get all() {
    return t('All')
  },
  get working() {
    return t('Working')
  },
  get untested() {
    return t('Not tested')
  },
  get failed() {
    return t('Failed')
  },
}
const BIG_LIST = 300
const ROW_H = 52

/** The first image on the clipboard or in a drop, if any. */
function imageOf(items: DataTransferItemList | undefined): Blob | null {
  for (const it of items ?? []) if (it.kind === 'file' && it.type.startsWith('image/')) return it.getAsFile()
  return null
}

function sourceFor(text: string): ImportSource {
  const s = text.trim()
  return /^https?:\/\/\S+$/i.test(s) ? { from: 'url', url: s } : { from: 'text', text: s }
}

export default function VpnApp() {
  useLang()
  const { snap, link, error, call, onFinishRef, kind, activity, logs, clearActivity, clearLogs } = useEngine()
  const [page, setPage] = useState<Page>('servers')
  const [paletteOpen, setPaletteOpen] = useState(false)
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
      // Load the other pages while idle, so switching to them never waits on a download.
      const idle = window.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 300))
      idle(() => void Promise.all([import('./pages/Overview'), import('./pages/Rules'), import('./pages/Activity'), import('./pages/Logs'), import('./pages/Settings')]))
    }
  }, [snap])

  const [filter, setFilter] = useState<Filter>('all')
  const [groupPick, setGroup] = useState<string | null>(null)
  const [q, setQ] = useState('')
  const [sortDelay, setSortDelay] = useState<0 | 1 | -1>(0)
  const [selPick, setSel] = useState<string | null>(null)

  const [single, setSingle] = useState<string | null>(null)
  const [pending, setPending] = useState<Set<string>>(new Set())
  const [announce, setAnnounce] = useState('')
  const [addOpen, setAddOpen] = useState(false)
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null)
  const queued = useRef<string | null>(null)
  const removeFailedRef = useRef<() => void>(() => {})
  const [menuFor, setMenuFor] = useState<string | null>(null)
  const subs = snap?.subs ?? []
  const [renaming, setRenaming] = useState<string | null>(null)
  const [nameDraft, setNameDraft] = useState('')
  const commitRename = (id: string, old: string) => {
    const next = nameDraft.trim()
    setRenaming(null)
    if (next && next !== old) void call({ type: 'rename_server', id, name: next }).catch(() => {})
  }
  const searchRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)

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
    if (sortDelay === 1) {
      // Fastest first, re-ranked as results arrive: working by delay, then servers still being tested, then the rest.
      const since = testingNow?.started_at ?? 0
      const tier = (s: Row) => {
        if (busy && pending.has(s.id) && !(s.tested_at && s.tested_at > since)) return 1
        if (s.result === 'ok' || s.result === 'slow') return 0
        return s.result === 'untested' ? 2 : 3
      }
      r = [...r].sort((a, b) => tier(a) - tier(b) || (a.delay ?? 0) - (b.delay ?? 0))
    } else if (sortDelay === -1) {
      r = [...r].sort((a, b) => {
        if (a.delay == null && b.delay == null) return 0
        if (a.delay == null) return 1
        if (b.delay == null) return -1
        return b.delay - a.delay
      })
    }
    return r
  }, [inGroup, filter, q, sortDelay, busy, pending, testingNow?.started_at])

  // Until you pick a server, the list highlights the fastest working one, the same server the sidebar would connect to.
  const bestRow = rows.filter((r) => r.result === 'ok' || r.result === 'slow').sort((x, y) => (x.delay ?? 1e9) - (y.delay ?? 1e9))[0]
  const sel = rows.some((r) => r.id === selPick) ? selPick : (bestRow?.id ?? rows[0]?.id ?? null)
  const shownMsg = rows.length === 0 ? t('No servers match') : t('{n} servers shown', { n: rows.length })

  useEffect(() => {
    onFinishRef.current = (e) => {
      setPending(new Set())
      const one = single
      setSingle(null)
      if (e.cancelled) {
        toast(t('Test stopped'), { description: t('{ok} of {total} answered before you stopped it.', { ok: e.ok, total: e.total }) })
        return
      }
      if (one && e.total === 1) {
        const s = snap?.servers.find((x) => x.id === one)
        const name = s?.name ?? t('Server')
        const msg = e.ok ? t('{name} works', { name }) : t('{name} still fails', { name })
        if (e.ok) toast.success(msg)
        else toast.error(msg)
        setAnnounce(msg)
        return
      }
      const failedNow = (e.total - e.ok) > 0 && !e.removed
      toast.success(t('Test finished: {ok} of {total} work', { ok: e.ok, total: e.total }), {
        description: e.removed ? t('Removed {n} failed servers', { n: e.removed }) : e.ok ? t('The fastest are at the top.') : t('Check the subscription or try again later.'),
        action: failedNow && e.ok ? { label: t('Remove failed'), onClick: () => removeFailedRef.current() } : undefined,
      })
      setAnnounce(t('Test finished, {ok} of {total} work', { ok: e.ok, total: e.total }))
    }
  }, [onFinishRef, single, snap?.servers])

  const runImport = async (source: ImportSource) => {
    const id = toast.loading(source.from === 'url' ? t('Updating subscription…') : source.from === 'v2rayn' || source.from === 'app' ? t('Reading the other app…') : t('Adding servers…'))
    try {
      const r = await call<ImportSummary>({ type: 'import', source }, { quiet: true })
      const bits = [
        r.subscriptions ? t('{n} subscriptions brought over', { n: r.subscriptions }) : '',
        r.duplicates ? t('{n} already in the list', { n: r.duplicates }) : '',
        r.skipped.length ? t('{n} skipped', { n: r.skipped.length }) : '',
      ]
        .filter(Boolean)
        .join(t(', '))
      if (r.added === 0 && r.skipped.length && !r.duplicates) toast.error(t('Nothing was added'), { id, description: r.skipped[0] })
      else toast.success(r.added ? (r.added === 1 ? t('Added 1 server') : t('Added {n} servers', { n: r.added })) : t('Your list is up to date'), { id, description: bits || undefined })
      // Show what came in, and test it unless that's turned off in Settings › Testing.
      const ids = r.ids ?? []
      if (ids.length) {
        setPage('servers')
        setFilter('all')
        setQ('')
        setGroup(r.group ?? null)
        const s = await call<Settings>({ type: 'get_settings' }, { quiet: true }).catch(() => null)
        if (s?.test_after_import !== false) testIds(ids)
      }
      return true
    } catch (e) {
      toast.error(t("Couldn't add servers"), { id, description: String(e) })
      return false
    }
  }

  const importQr = async (image: Blob) => {
    const id = toast.loading(t('Reading the QR code…'))
    try {
      const { readQrCodes } = await import('./qr')
      const codes = await readQrCodes(image)
      if (!codes.length) {
        toast.error(t('No QR code found in that image'), { id, description: t('Try a sharper screenshot, or crop it closer to the code.') })
        return false
      }
      toast.dismiss(id)
      return runImport(sourceFor(codes.join('\n')))
    } catch (e) {
      toast.error(t("Couldn't read that image"), { id, description: String(e) })
      return false
    }
  }

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return
      if (e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setPaletteOpen((v) => !v)
        return
      }
      const n = Number(e.key)
      if (n >= 1 && n <= PAGES.length) {
        e.preventDefault()
        setPage(PAGES[n - 1])
      } else if (e.key.toLowerCase() === 'u') {
        e.preventDefault()
        void updateSubs(call, null)
      } else if (e.key.toLowerCase() === 'f' && page === 'servers') {
        e.preventDefault()
        searchRef.current?.focus()
      }
    }
    const paste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement | null
      if (el && (el.closest('input, textarea, [contenteditable="true"]') || addOpen)) return
      const text = e.clipboardData?.getData('text') ?? ''
      if (!text.trim()) {
        const img = imageOf(e.clipboardData?.items)
        if (!img) return
        e.preventDefault()
        void importQr(img)
        return
      }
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
    setSortDelay(1)
    setAnnounce(list.length === 1 ? t('Testing 1 server') : t('Testing {n} servers', { n: list.length }))
    call({ type: 'test', ids: group || ids ? list : null, kind: 'real', concurrency: null }).catch(() => setPending(new Set()))
  }

  const stopTest = () => void call({ type: 'cancel_test' }).catch(() => {})

  // Servers whose last real test failed; the engine keeps the one you're connected to.
  const failedIds = servers.filter((s) => s.result === 'failed' && s.id !== snap?.conn.live_id).map((s) => s.id)
  const removeFailed = () => {
    if (busy || !failedIds.length) return
    void call<number>({ type: 'remove_failed' })
      .then((n) => {
        const msg = t('Removed {n} failed servers', { n })
        toast.success(msg, { description: t('Servers from a subscription come back on its next update if the provider still lists them.') })
        setAnnounce(msg)
      })
      .catch(() => {})
  }
  useEffect(() => {
    removeFailedRef.current = removeFailed
  })

  const connect = (id: string, opts: { fromList?: boolean } = {}) => {
    const s = servers.find((x) => x.id === id)
    if (!s) return
    // A pick made while a switch is running is queued; the latest pick wins.
    if (phase === 'connecting') {
      if (target !== id) queued.current = id
      setSel(id)
      return
    }
    if (on && liveId === id) {
      if (opts.fromList) return
      void call({ type: 'disconnect' }).catch(() => {})
      return
    }
    if (s.result === 'unsupported') {
      setSel(id)
      toast.warning(t("{name} can't be used yet", { name: s.name }), { description: t('This app does not support its protocol yet.') })
      return
    }
    void call({ type: 'connect', id }).catch(() => {})
  }

  useEffect(() => {
    if (phase === 'connecting' || !queued.current) return
    const id = queued.current
    queued.current = null
    if (!(phase === 'on' && liveId === id)) void call({ type: 'connect', id }).catch(() => {})
  }, [phase, liveId, call])

  const remove = (id: string) => {
    if (confirmRemove !== id) {
      setConfirmRemove(id)
      setTimeout(() => setConfirmRemove((c) => (c === id ? null : c)), 4000)
      return
    }
    setConfirmRemove(null)
    const s = servers.find((x) => x.id === id)
    void call({ type: 'remove', ids: [id] }).then(() => toast(s ? t('Removed {name}', { name: s.name }) : t('Removed the server')))
  }

  const typed = useRef('')
  const typedAt = useRef(0)
  const onKey = (e: React.KeyboardEvent) => {
    const ids = rows.map((r) => r.id)
    const i = sel ? ids.indexOf(sel) : -1
    let n = -1
    if (e.key === 'ArrowDown') n = Math.min(ids.length - 1, i + 1)
    else if (e.key === 'ArrowUp') n = Math.max(0, i - 1)
    else if (e.key === 'Home') n = 0
    else if (e.key === 'End') n = ids.length - 1
    else if (e.key === 'Enter' && sel) connect(sel, { fromList: true })
    else if (e.key === 'F2' && cur) {
      e.preventDefault()
      setNameDraft(cur.name)
      setRenaming(cur.id)
    } else if (e.key === 'Delete' && sel) remove(sel)
    else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && /\S/.test(e.key)) {
      // Type the start of a name to jump to it, like a file list.
      const now = Date.now()
      typed.current = now - typedAt.current < 800 ? typed.current + e.key.toLowerCase() : e.key.toLowerCase()
      typedAt.current = now
      const hit = rows.findIndex((r) => r.name.toLowerCase().startsWith(typed.current))
      if (hit >= 0) n = hit
    }
    if (n >= 0) {
      e.preventDefault()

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
    const tst = isTesting(s.id)
    const r = RES[tst ? 'testing' : s.result]
    const isLive = protectedNow && liveId === s.id
    const isTarget = phase === 'connecting' && target === s.id
    return (
      <div
        key={s.id}
        id={`hy-${s.id}`}
        data-id={s.id}
        role="option"
        aria-selected={isSel}
        aria-label={[s.name, `${s.protocol} ${s.transport}`, s.delay != null ? t('{n} milliseconds', { n: s.delay }) : t('no delay measured'), r.t, isLive ? t('connected') : ''].filter(Boolean).join(t(', '))}
        className={`row cols ${isSel ? 'active' : ''} ${isLive ? 'is-live' : ''}`}
        style={style}
        onClick={() => {

          setSel(s.id)
        }}
        onDoubleClick={() => connect(s.id, { fromList: true })}
      >
        <span className="bgh" />
        <span className="sig" aria-hidden>
          <Signal delay={s.delay} result={tst ? 'testing' : s.result} />
          <span className={`ms ${s.result}`}>{tst ? t('testing') : s.delay != null ? ms(s.delay) : s.result === 'failed' ? t('failed') : s.result === 'unsupported' ? t('n/a') : t('not tested')}</span>
        </span>
        <span className="who" aria-hidden>
          <b>
            <Fit className="nm-t" text={s.name} />
            {isLive && <span className="live">{t('Live')}</span>}
          </b>
          <small>{s.group}</small>
        </span>
        <span className="tags" aria-hidden>
          <i>{s.protocol}</i>
          {s.security !== 'none' && <i>{s.security}</i>}
          <i>{s.transport}</i>
        </span>
        <span className="act">
          {isLive ? (
            <button className="row-btn live" tabIndex={-1} onClick={(e) => (e.stopPropagation(), void call({ type: 'disconnect' }).catch(() => {}))}>
              <span className="on-text">{t('Connected')}</span>
              <span className="off-text">{t('Disconnect')}</span>
            </button>
          ) : (
            <button className="row-btn" tabIndex={-1} onClick={(e) => (e.stopPropagation(), connect(s.id, { fromList: true }))}>
              {isTarget ? t('Connecting…') : protectedNow ? t('Switch') : t('Connect')}
            </button>
          )}
        </span>
      </div>
    )
  }

  const conflicts = snap?.conflicts ?? []
  const picked = servers.find((s) => s.id === selPick)
  // The sidebar connects to the server you picked; if you never picked one, to the fastest working one.
  const fastestWorking = [...servers].filter((s) => s.result === 'ok' || s.result === 'slow').sort((x, y) => (x.delay ?? 1e9) - (y.delay ?? 1e9))[0]
  const chosen = picked ?? fastestWorking ?? servers.find((s) => s.id === sel)
  const errorCount = useMemo(() => logs.filter((l) => l.level === 'error').length, [logs])
  // Whole PC first, then leaving VPN mode, so the reconnect after it already has the right ports.
  const setMode = async (m: Mode) => {
    try {
      if (m === 'vpn') return void (await call({ type: 'set_vpn_mode', enabled: true }))
      if ((conn?.system_proxy ?? false) !== (m === 'system')) await call({ type: 'set_system_proxy', enabled: m === 'system' })
      if (conn?.vpn_mode) await call({ type: 'set_vpn_mode', enabled: false })
    } catch {
      // the call already explained it
    }
  }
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
    addServers: () => setAddOpen(true),
    engineDown,
  }
  const engineMsg = error ?? (snap && !snap.core.verified ? `${t('The Xray engine failed its integrity check.')} ${snap.core.error ?? ''}` : link.error ?? t('Starting the engine…'))

  return (
    <div className="hy dark">
      <style>{CSS}</style>
      <Toaster theme="dark" position={getLang() === 'fa' ? 'bottom-left' : 'bottom-right'} dir={getLang() === 'fa' ? 'rtl' : 'ltr'} />
      <aside className="side" aria-label={t('Sidebar')}>
        <div className="brand" aria-hidden="true">
          <img src={logo} alt="" width={28} height={28} />
          <span className="wm">TunRay</span>
          {kind === 'demo' && <span className="demo">{t('Demo data')}</span>}
        </div>
        <button className="cmdk-btn" onClick={() => setPaletteOpen(true)}>
          <Search size={14} aria-hidden />
          <span>{t('Search or command')}</span>
          <kbd>Ctrl K</kbd>
        </button>
        <nav aria-label={t('Main')}>
          <button className="nav" aria-current={page === 'overview' ? 'page' : undefined} onClick={() => setPage('overview')}>
            <LayoutDashboard />
            {t('Overview')}
          </button>
          <button className="nav" aria-current={page === 'servers' && group == null ? 'page' : undefined} onClick={() => (setPage('servers'), setGroup(null))}>
            <ServerIcon />
            {t('Servers')}
            <span className="cnt">{servers.length}</span>
          </button>
          {groups.map(([g, n]) => {
            const sub = subs.find((x) => x.name === g)
            return (
              <div key={g} className={`nav-sub-wrap${sub ? ' is-sub' : ''}`}>
                <button className="nav sub" aria-current={page === 'servers' && group === g ? 'page' : undefined} onClick={() => (setPage('servers'), setGroup(g))}>
                  {sub ? <Rss className="sub-glyph" /> : <Link2 />}
                  <Fit className="gname" text={g} />
                  <span className="cnt">{n}</span>
                </button>
                {sub && (
                  <button className="sub-upd" aria-label={t('Update {name}', { name: g })} title={t('Update now')} disabled={engineDown || sub.updating} onClick={() => void updateSubs(call, [sub.id])}>
                    <RefreshCw size={13} className={sub.updating ? 'animate-spin' : undefined} />
                  </button>
                )}
              </div>
            )
          })}
          <button className="nav" aria-current={page === 'rules' ? 'page' : undefined} onClick={() => setPage('rules')}>
            <Route />
            {t('Rules')}
            {(snap?.rule_count ?? 0) > 0 && snap?.routing_mode !== 'global' && <span className="cnt">{snap?.rule_count}</span>}
            {snap?.routing_mode === 'global' && <span className="cnt">{t('Global')}</span>}
          </button>
          <button className="nav" aria-current={page === 'activity' ? 'page' : undefined} onClick={() => setPage('activity')}>
            <ActivityIcon />
            {t('Activity')}
            {activity.size > 0 && <span className="cnt">{activity.size}</span>}
          </button>
          <button className="nav" aria-current={page === 'logs' ? 'page' : undefined} onClick={() => setPage('logs')}>
            <ScrollText />
            {t('Logs')}
            {errorCount > 0 && <span className="cnt err" aria-label={t('Errors: {n}', { n: errorCount })}>{errorCount}</span>}
          </button>
          <button className="nav" aria-current={page === 'settings' ? 'page' : undefined} onClick={() => setPage('settings')} style={{ marginTop: 'auto' }}>
            <Settings2 />
            {t('Settings')}
          </button>
        </nav>
        <ConnModule
          phase={phase}
          switching={switching}
          server={phase === 'on' || switching ? live : phase === 'connecting' ? tgt : chosen}
          verifiedMs={conn?.verified_ms}
          since={conn?.since}
          mode={modeOf(conn)}
          conflicts={conflicts}
          disabled={engineDown}
          compact={page === 'overview'}
          onConnect={() => {
            const target = chosen
            if (target) connect(target.id)
          }}
          onDisconnect={() => void call({ type: 'disconnect' }).catch(() => {})}
          onMode={setMode}
        />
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
            <h1>{group ?? t('Servers')}</h1>
            <div className="sub">
              {t('{n} servers · {working} work · {failed} failed', { n: inGroup.length, working: counts.working, failed: counts.failed })}
            </div>
          </div>
          <div style={{ flex: 1 }} />
          <label className="search">
            <Search size={15} aria-hidden />
            <input ref={searchRef} value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder={t('Search servers')} aria-label={t('Search servers')} />
            {q ? (
              <button type="button" className="field-clear" aria-label={t('Clear search')} onClick={() => (setQ(''), searchRef.current?.focus())}>
                <X size={12} />
              </button>
            ) : (
              <kbd aria-hidden>Ctrl F</kbd>
            )}
          </label>
          <Tooltip>
            <TooltipTrigger
              render={<button className={`btn ghost test${busy ? ' busy' : ''}`} onClick={() => (busy ? stopTest() : testIds(null))} aria-disabled={engineDown || inGroup.length === 0} aria-describedby="hy-test-status" />}
            >
              {busy ? <Square size={13} aria-hidden /> : <Play size={15} aria-hidden />}
              {busy && testingNow ? (
                <>
                  <span className="num">{t('{done} of {total}', { done: testingNow.done, total: testingNow.total })}</span>
                  <span className="track" aria-hidden>
                    <i style={{ width: `${testingNow.total ? (testingNow.done / testingNow.total) * 100 : 0}%` }} />
                  </span>
                </>
              ) : (
                <>{group ? t('Test group') : t('Test all')}</>
              )}
            </TooltipTrigger>
            <TooltipContent>{busy ? t('Stop the test') : t('Real delay test through Xray for every server shown')}</TooltipContent>
          </Tooltip>
          <span id="hy-test-status" className="sr-only" aria-live="polite">
            {announce}
          </span>
          <span className="sr-only" aria-live="polite">
            {shownMsg}
          </span>
          <Tooltip>
            <TooltipTrigger
              render={
                <button
                  className="btn ghost upd"
                  aria-label={t('Update subscriptions')}
                  aria-disabled={engineDown}
                  onClick={() => {
                    if (engineDown) return
                    if (subs.length) return void updateSubs(call, null)
                    // Servers added from links, a QR code or another app have no address to download again.
                    if (servers.length) {
                      toast.info(t('Nothing to download'), { description: t('These servers were added from links, a QR code or another app, so there is no subscription to update. Testing them instead.') })
                      return testIds(null)
                    }
                    toast.info(t('No subscriptions yet'), { description: t('Paste your subscription address here once, and it updates from then on.') })
                    setAddOpen(true)
                  }}
                />
              }
            >
              <RefreshCw size={14} className={subs.some((x) => x.updating) ? 'animate-spin' : undefined} aria-hidden />
              <span className="lbl">{t('Update')}</span>
            </TooltipTrigger>
            <TooltipContent>{subs.length ? t('Download your subscriptions again (Ctrl U)') : t('Add a subscription to keep servers up to date')}</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger render={<button className="btn ghost" onClick={() => setAddOpen(true)} aria-disabled={engineDown} />}>
              <Plus size={15} aria-hidden />
              {t('Add servers')}
              <kbd>Ctrl V</kbd>
            </TooltipTrigger>
            <TooltipContent>{t('Paste links, add a subscription or import from v2rayN')}</TooltipContent>
          </Tooltip>
        </header>

        {servers.length === 0 && snap ? (
          <Onboarding onPick={() => setAddOpen(true)} />
        ) : (
          <>
            <div className="row2">
              <Tabs
                label={t('Show servers')}
                value={filter}
                onChange={setFilter}
                items={(['all', 'working', 'untested', 'failed'] as Filter[]).map((f) => ({ value: f, label: LABEL[f], count: counts[f], tone: f === 'failed' ? ('error' as const) : undefined }))}
              />
              {failedIds.length > 0 && !busy && (
                <Tooltip>
                  <TooltipTrigger render={<button className="btn ghost rm-failed" onClick={removeFailed} aria-disabled={engineDown} />}>
                    <Trash2 size={14} aria-hidden />
                    {t('Remove {n} failed', { n: failedIds.length })}
                  </TooltipTrigger>
                  <TooltipContent>{t('Remove every server whose last test failed, except the one you are connected to')}</TooltipContent>
                </Tooltip>
              )}
            </div>

            <div className="body">
              <div className="listwrap">
                <div className="thead cols">
                  <span>
                    <button onClick={() => setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0))} aria-label={sortDelay === 1 ? t('Sort by delay: fastest first') : sortDelay === -1 ? t('Sort by delay: slowest first') : t('Sort by delay: off')}>
                      {t('Delay')} {sortDelay === 1 ? <ArrowUp size={12} /> : sortDelay === -1 ? <ArrowDown size={12} /> : <ChevronsUpDown size={12} />}
                    </button>
                  </span>
                  <span>{t('Server')}</span>
                  <span>{t('Protocol')}</span>
                  <span />
                </div>
                {rows.length === 0 ? (
                  <div className="empty">
                    <SearchX size={28} aria-hidden />
                    <div>{q ? t('No servers match “{q}”.', { q }) : t('No servers match this filter.')}</div>
                    <button
                      className="btn ghost"
                      onClick={() => {
                        setQ('')
                        setFilter('all')
                        setTimeout(() => searchRef.current?.focus(), 0)
                      }}
                    >
                      {t('Clear search and filters')}
                    </button>
                  </div>
                ) : (
                  <ContextMenu
                    onOpenChange={(open) => {
                      if (!open) setMenuFor(null)
                    }}
                  >
                    <ContextMenuTrigger
                      render={
                        <div
                          ref={listRef}
                          className="list"
                          role="listbox"
                          aria-label={t('Server list')}
                          tabIndex={0}
                          aria-activedescendant={cur ? `hy-${cur.id}` : undefined}
                          onKeyDown={onKey}
                          onContextMenu={(e) => {
                            const id = (e.target as HTMLElement).closest<HTMLElement>('[data-id]')?.dataset.id ?? null
                            setMenuFor(id)
                            if (id) setSel(id)
                          }}
                        />
                      }
                    >
                      {big ? (
                        <div style={{ height: virtual.getTotalSize(), position: 'relative' }}>
                          {virtual.getVirtualItems().map((v) => renderRow(rows[v.index], { position: 'absolute', top: 0, left: 0, right: 0, transform: `translateY(${v.start}px)` }))}
                        </div>
                      ) : (
                        rows.map((s) => renderRow(s))
                      )}
                    </ContextMenuTrigger>
                    <ServerMenu
                      server={servers.find((s) => s.id === menuFor)}
                      live={protectedNow && liveId === menuFor}
                      connected={protectedNow}
                      busy={isTesting(menuFor ?? '')}
                      onConnect={(id) => connect(id)}
                      onDisconnect={() => void call({ type: 'disconnect' }).catch(() => {})}
                      onTest={(id) => testIds([id])}
                      onRename={(s) => {
                        setNameDraft(s.name)
                        setRenaming(s.id)
                      }}
                      onShowGroup={(g) => setGroup(g)}
                      onRemove={(id) => {
                        const name = servers.find((x) => x.id === id)?.name
                        void call({ type: 'remove', ids: [id] }).then(() => toast(name ? t('Removed {name}', { name }) : t('Removed the server')))
                      }}
                      onTestAll={() => testIds(null)}
                      failedCount={busy ? 0 : failedIds.length}
                      onRemoveFailed={removeFailed}
                      onAdd={() => setAddOpen(true)}
                    />
                  </ContextMenu>
                )}
              </div>

              <aside className="insp" aria-label={t('Server details')}>
                {cur ? (
                    <div key={cur.id} style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                      <div className="ih">
                        <span className="flag sigtile" aria-hidden>
                          <Signal delay={cur.delay} result={isTesting(cur.id) ? 'testing' : cur.result} />
                        </span>
                        <div style={{ minWidth: 0, flex: 1 }}>
                          {renaming === cur.id ? (
                            <input
                              className="ih-rename"
                              value={nameDraft}
                              autoFocus
                              aria-label={t('Server name')}
                              onChange={(e) => setNameDraft(e.target.value)}
                              onBlur={() => commitRename(cur.id, cur.name)}
                              onKeyDown={(e) => {
                                if (e.key === 'Enter') commitRename(cur.id, cur.name)
                                if (e.key === 'Escape') setRenaming(null)
                              }}
                            />
                          ) : (
                            <h2 className="ih-name">
                              <Fit text={cur.name} min={0.72} />
                              <button
                                className="icon-btn ih-edit"
                                aria-label={t('Rename {name}', { name: cur.name })}
                                title={t('Rename')}
                                onClick={() => {
                                  setNameDraft(cur.name)
                                  setRenaming(cur.id)
                                }}
                              >
                                <Pencil size={13} />
                              </button>
                            </h2>
                          )}
                          <div className="sb">{cur.group}</div>
                        </div>
                        <span className="pill" style={{ background: RES[cur.result].bg, color: RES[cur.result].fg }}>
                          {RES[cur.result].t}
                        </span>
                      </div>

                      {cur.reason && (
                        <div className="warn" role="note">
                          <AlertTriangle size={16} style={{ flex: 'none', marginTop: 1 }} aria-hidden />
                          <span>{cur.reason.replace(/\.$/, '')}.{cur.result === 'failed' ? ` ${t('Update the subscription or test again before connecting.')}` : ''}</span>
                        </div>
                      )}

                      {(cur.result === 'failed' || cur.result === 'untested') && !(on && liveId === cur.id) && (
                        <button
                          className="cta"
                          style={{ background: cur.result === 'failed' ? 'var(--accent)' : 'rgba(255,255,255,.08)', color: cur.result === 'failed' ? '#fff' : 'var(--t1)' }}
                          aria-disabled={busy || engineDown}
                          onClick={() => {
                            if (busy || engineDown) return
                            setSingle(cur.id)
                            testIds([cur.id])
                          }}
                        >
                          {single === cur.id ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Play size={16} aria-hidden />}
                          {single === cur.id ? t('Testing…') : cur.result === 'failed' ? t('Test again') : t('Test this server')}
                        </button>
                      )}
                      <motion.button
                        whileTap={{ scale: 0.98 }}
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
                        {on && liveId === cur.id ? t('Disconnect') : phase === 'connecting' && target === cur.id ? t('Connecting…') : cur.result === 'failed' ? t('Try anyway') : on ? t('Switch to {name}', { name: cur.name }) : t('Connect')}
                      </motion.button>

                      <div>
                        <div className="gh">{t('Performance')}</div>
                        <div className="grp">
                          <div className="kv"><span>{t('Delay')}</span><span>{cur.delay != null ? ms(cur.delay) : '—'}</span></div>
                          <div className="kv"><span>{t('TCP ping')}</span><span>{cur.pingMs != null ? ms(cur.pingMs) : '—'}</span></div>
                          <div className="kv"><span>{t('Last tested')}</span><span>{ago(cur.tested_at)}</span></div>
                        </div>
                      </div>
                      <div>
                        <div className="gh">{t('Configuration')}</div>
                        <div className="grp">
                          <div className="kv"><span>{t('Protocol')}</span><span>{cur.protocol}</span></div>
                          <div className="kv"><span>{t('Transport')}</span><span>{cur.transport}</span></div>
                          <div className="kv"><span>{t('Security')}</span><span>{cur.security === 'none' ? t('None') : cur.security}</span></div>
                          <div className="kv"><span>{t('Port')}</span><span>{cur.port}</span></div>
                          <div className="kv"><span>{t('Group')}</span><span>{cur.group}</span></div>
                        </div>
                      </div>
                      {!(liveId === cur.id && protectedNow) && (
                        <button className="btn ghost danger" onClick={() => remove(cur.id)}>
                          <Trash2 size={14} aria-hidden />
                          {confirmRemove === cur.id ? t('Click again to remove') : t('Remove server')}
                        </button>
                      )}
                    </div>
                  ) : (
                    <div className="empty">{t('No server selected.')}</div>
                  )}
              </aside>
            </div>
          </>
        )}
        </>
        )}
      </main>
      <Palette
        open={paletteOpen}
        onOpenChange={setPaletteOpen}
        servers={servers}
        liveId={liveId}
        phase={phase}
        mode={modeOf(conn)}
        fastest={fastestWorking}
        go={setPage}
        connect={(id) => connect(id)}
        disconnect={() => void call({ type: 'disconnect' }).catch(() => {})}
        testAll={() => testIds(null)}
        failedCount={busy ? 0 : failedIds.length}
        removeFailed={removeFailed}
        addServers={() => setAddOpen(true)}
        subCount={snap?.subs?.length ?? 0}
        updateSubs={() => void updateSubs(call, null)}
        setMode={setMode}
      />
      <AddDialog open={addOpen} onOpenChange={setAddOpen} onImport={runImport} onImage={importQr} demo={kind === 'demo'} call={call} />
    </div>
  )
}

function Onboarding({ onPick }: { onPick: () => void }) {
  return (
    <div className="onb">
      <div className="onb-mark" aria-hidden>
        <img src={logo} alt="" width={44} height={44} />
        <span className="wm">TunRay</span>
      </div>
      <h2>{t('Add your servers')}</h2>
      <p>{t('This app connects through servers you bring. Paste share links or a subscription URL, or bring over what you already use in another app.')}</p>
      <div className="onb-grid">
        <button className="onb-card" onClick={onPick}>
          <ClipboardPaste size={20} aria-hidden />
          <span className="t">{t('Paste links')}</span>
          <span className="d">{t('vless://, vmess://, trojan://, ss://. Or press Ctrl V anywhere.')}</span>
        </button>
        <button className="onb-card" onClick={onPick}>
          <Globe size={20} aria-hidden />
          <span className="t">{t('Subscription URL')}</span>
          <span className="d">{t('An https:// link from your provider. Updates keep your test results.')}</span>
        </button>
        <button className="onb-card" onClick={onPick}>
          <Database size={20} aria-hidden />
          <span className="t">{t('Import from another app')}</span>
          <span className="d">{t('Your servers and groups from v2rayN or NekoRay. The other app is only read, never changed.')}</span>
        </button>
      </div>
    </div>
  )
}

function AddDialog({
  open,
  onOpenChange,
  onImport,
  onImage,
  demo,
  call,
}: {
  open: boolean
  onOpenChange: (v: boolean) => void
  onImport: (s: ImportSource) => Promise<boolean>
  onImage: (image: Blob) => Promise<boolean>
  demo: boolean
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
}) {
  const [text, setText] = useState('')
  const [busy, setBusy] = useState(false)
  const [dragging, setDragging] = useState(false)
  const fileRef = useRef<HTMLInputElement>(null)
  const fromImage = async (img: Blob | null | undefined) => {
    if (!img) return
    setBusy(true)
    const ok = await onImage(img)
    setBusy(false)
    if (ok) {
      setText('')
      onOpenChange(false)
    }
  }
  const [apps, setApps] = useState<DetectedApp[] | null>(null)
  useEffect(() => {
    if (!open) return
    // Only installs that hold servers this app can bring over are offered.
    call<DetectedApp[]>({ type: 'detect_apps' }, { quiet: true })
      .then((list) => setApps(list.filter((a) => !a.note && a.profiles > 0)))
      .catch(() => setApps([]))
  }, [open, call])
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
    <Dialog open={open} onOpenChange={(o) => (o || setApps(null), onOpenChange(o))}>
      <DialogContent
        className={`hy-dlg dark sm:max-w-[520px]${dragging ? ' dropping' : ''}`}
        onDragOver={(e) => {
          if ([...e.dataTransfer.items].some((i) => i.type.startsWith('image/'))) {
            e.preventDefault()
            setDragging(true)
          }
        }}
        onDragLeave={() => setDragging(false)}
        onDrop={(e) => {
          setDragging(false)
          const img = imageOf(e.dataTransfer.items)
          if (!img) return
          e.preventDefault()
          void fromImage(img)
        }}
      >
        <DialogTitle>{t('Add servers')}</DialogTitle>
        <DialogDescription>{t('Paste one or more share links, a base64 subscription, or a subscription URL.')}</DialogDescription>
        <textarea
          autoFocus
          value={text}
          onChange={(e) => setText(e.target.value)}
          onPaste={(e) => {
            const img = e.clipboardData.getData('text').trim() ? null : imageOf(e.clipboardData.items)
            if (!img) return
            e.preventDefault()
            void fromImage(img)
          }}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && src) void submit(src)
          }}
          placeholder={'vless://…\nhttps://provider.example/sub'}
          aria-label={t('Links or subscription URL')}
          rows={6}
          spellCheck={false}
        />
        <div className="dlg-foot">
          <span className="dlg-hint">{t('A whole Clash or sing-box config also works.')}</span>
          <div style={{ flex: 1 }} />
          <button className="btn primary" disabled={!src || busy} onClick={() => src && void submit(src)}>
            {busy && <Loader2 size={14} className="animate-spin" aria-hidden />}
            {src?.from === 'url' ? t('Add subscription') : t('Add')}
            <kbd>Ctrl Enter</kbd>
          </button>
        </div>
        <div className="apps">
          <div className="apps-h">{t('From a QR code')}</div>
          <div className="qr-row">
            <QrCode size={18} aria-hidden />
            <span className="apps-who">
              <b>{t('Open a screenshot or photo of the code')}</b>
              <small>{t('Or drop it here, or paste it with Ctrl V. From a phone: share the server as a QR code in v2rayNG, Hiddify or NekoBox, take a screenshot and send it to this PC.')}</small>
            </span>
            <button className="btn ghost small" disabled={busy} onClick={() => fileRef.current?.click()}>
              {t('Open image')}
            </button>
            <input
              ref={fileRef}
              type="file"
              accept="image/png,image/jpeg,image/webp,image/bmp,image/gif"
              hidden
              onChange={(e) => {
                const f = e.target.files?.[0]
                e.target.value = ''
                void fromImage(f)
              }}
            />
          </div>
        </div>
        <div className="apps">
          <div className="apps-h">{t('From another app on this PC')}</div>
          {apps == null ? (
            <div className="apps-empty">
              <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Looking for other apps…')}
            </div>
          ) : apps.length === 0 ? (
            <div className="apps-empty">{demo ? t('Works in the desktop app') : t('No servers to bring over from v2rayN or NekoRay on this PC.')}</div>
          ) : (
            <ul className="apps-list">
              {apps.map((a) => (
                <li key={a.app + a.path}>
                  <Database size={15} aria-hidden />
                  <span className="apps-who">
                    <b>{a.name}</b>
                    <small title={a.path}>{a.path}</small>
                  </span>
                  <button className="btn ghost small" disabled={busy} onClick={() => void submit({ from: 'app', app: a.app, path: a.path })}>
                    {t('Import {n}', { n: a.profiles })}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>
      </DialogContent>
    </Dialog>
  )
}
