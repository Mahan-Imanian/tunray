// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { Suspense, lazy, startTransition, useEffect, useMemo, useRef, useState } from 'react'
import { motion } from 'motion/react'
import { Toaster, toast } from 'sonner'
import { AlertTriangle, Check, CheckCircle2, Copy, FolderInput, FolderPlus, Info, MoreHorizontal, XCircle, ArrowDown, ArrowUp, ChevronsUpDown, CircleGauge, Globe, LayoutDashboard, Link2, Loader2, Minus, Play, Plus, Power, ScrollText, Search, SearchX, Square, Trash2, X, Pencil, RefreshCw, Rss } from 'lucide-react'
import { ArrowsRightLeftIcon, Cog6ToothIcon, ServerStackIcon, SignalIcon } from '@heroicons/react/24/outline'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { CSS } from './style'
import { RES, ago, fastestOf, matchesSearch, toRow, type Row } from './rows'
import { useEngine } from './useEngine'
import { DECIDE_MS, ERROR_MS, engineText, notify, setLogsOpener } from './notify'
import { setDisconnect, setNextBest, setPlanOver, setSettingsOpener, setWarpFinder } from './failures'
import { ServerList, type ServerListHandle } from './ServerList'
import { keepView, mark, onTrayRequest, openLink, takeTrayRequest, watchTraffic } from './backend'
import { ConnModule } from './ConnModule'
import { Palette } from './Palette'
import { MenuRow, setMenuRow } from './menuRow'
import { isPaletteOpen, setPaletteOpen } from './paletteStore'
import { openSettingsAt } from './pages/settingsIndex'
import { Signal, Tabs } from './controls'
import { FlagTile } from './Flag'
import { countryName, getLang, known, mbps, ms, speedReason, t, useLang } from './i18n'
import { NEEDS_DEVICE_ID, planEnds, updateSubs } from './subsActions'
import { SYSTEM, ariaKeys, keys } from './system'
import { Usage } from './Usage'
import { turnOnVpn, vpnServiceReady } from './vpnService'
import { Fit } from './Fit'
import { useRail } from './useNarrow'
import { ServerMenu } from './ServerMenu'
import { FirstRun } from './FirstRun'
import { AddDialog, type Source } from './AddDialog'
import { UpdateOutcome, UpdatePill } from './UpdateUI'
import { WhatsNew } from './WhatsNew'
import { fileSource, imageOf, importable, sourceFor } from './importing'
import { AuthDialog } from './AuthDialog'
import { TrustDialog } from './TrustDialog'
import { EditLinkDialog } from './EditLinkDialog'
import { WarpSettingsDialog } from './WarpDialog'
import { WarpCountry } from './WarpCountry'
import { WarpSetupToast } from './WarpSetup'
import { ServicesCheck } from './ServicesCheck'
import { CleanIpDialog } from './CleanIpDialog'
import { EntryDialog } from './EntryDialog'
import { canHaveEntry } from './entry'
import { canShare, copyLinks } from './share'
import { ContextMenu } from '@/components/ui/context-menu'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { GroupDialog, type GroupAsk } from './GroupDialog'
import { listGroups, openGroups, testOf } from './groups'
import { Popover, PopoverContent, PopoverDescription, PopoverTitle, PopoverTrigger } from '@/components/ui/popover'
import logo from '../assets/tunray.png'
import { modeOf, type Page, type PageCtx } from './pages/common'
import { primeSettings } from './pages/useSettings'
import { early } from './early'
const Overview = early(() => import('./pages/Overview'))
const RulesPage = early(() => import('./pages/Rules'))
const ActivityPage = early(() => import('./pages/Activity'))
const LogsPage = early(() => import('./pages/Logs'))
const SettingsPage = early(() => import('./pages/Settings'))
// The QR encoder loads only when a QR code is first shown.
const ShareDialog = lazy(() => import('./ShareDialog').then((m) => ({ default: m.ShareDialog })))
const PAGES: Page[] = ['overview', 'servers', 'rules', 'activity', 'logs', 'settings']
import type { ImportSource, ImportSummary, Mode, NewIp, ServerView, Settings, SpeedResult, TestKind } from './types'
import { type Asked, askedAfter, NONE_ASKED, waitsForDelay, waitsForSpeed } from './asked'
import { Picker } from './Picker'
import { useEdges } from './useEdges'
import { useTheme } from './theme'
import { byName, loadView, saveView, workingForSpeed } from './view'

type ServerViewLite = Pick<ServerView, 'id' | 'name' | 'needs_auth' | 'has_auth'>

type Filter = 'all' | 'working' | 'untested' | 'failed'
const FILTERS: Filter[] = ['all', 'working', 'untested', 'failed']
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


const selectedText = (n: number) => (n === 1 ? t('1 server selected') : t('{n} servers selected', { n }))

/** Removes a group on the second press, or at once when nothing is in it. */
function RemoveGroup({ empty, onRemove }: { empty: boolean; onRemove: () => void }) {
  const [armed, setArmed] = useState(false)
  const go = armed || empty
  return (
    <DropdownMenuItem variant="destructive" className="mi-danger" closeOnClick={go} onClick={() => (go ? onRemove() : setArmed(true))}>
      <Trash2 size={14} /> {armed ? t('Click again to remove') : empty ? t('Remove group') : t('Remove with its servers')}
    </DropdownMenuItem>
  )
}

export default function VpnApp() {
  const lang = useLang()
  const theme = useTheme()
  const dark = theme === 'dark' ? ' dark' : ''
  const { snap, link, error, call, onFinishRef, onMovedRef, kind, activity, logs, clearActivity, clearLogs, traffic } = useEngine()
  const [saved] = useState(() => loadView(PAGES, FILTERS, { page: 'servers', group: null, filter: 'all' }))
  const [page, setPage] = useState<Page>(saved.page)
  useEffect(() => {
    setLogsOpener(() => setPage('logs'))
    setSettingsOpener((section) => {
      openSettingsAt(section)
      setPage('settings')
    })
    return () => {
      setLogsOpener(null)
      setSettingsOpener(null)
    }
  }, [])
  const servers = useMemo(() => (snap?.servers ?? []).map(toRow), [snap?.servers])
  const conn = snap?.conn
  const enginePhase = conn?.phase ?? 'off'
  const liveId = conn?.live_id ?? null
  const engineTarget = conn?.target_id ?? null
  // Optimistic: a click shows "connecting" at once, before the engine's reply arrives.
  const [optimistic, setOptimistic] = useState<string | null>(null)
  // Cancel and Disconnect show Not protected at once. Until the engine has reported off for a moment, a late push about
  // the servers it was stopping is ignored so it can't flip the window back to Connecting or Protected.
  const [halt, setHalt] = useState<{ ids: Set<string>; at: number } | null>(null)
  const halted = halt != null && enginePhase !== 'off' && [engineTarget, liveId].some((id) => id != null && halt.ids.has(id))
  const pendingClick = optimistic != null && !(enginePhase === 'connecting' && engineTarget === optimistic) && !(enginePhase === 'on' && liveId === optimistic)
  const phase = pendingClick ? 'connecting' : halted ? 'off' : enginePhase
  const target = pendingClick && enginePhase !== 'connecting' ? optimistic : halted ? null : engineTarget
  const on = phase === 'on'
  const testingNow = snap?.testing ?? null
  const busy = testingNow != null

  // Live speeds come only while connected and the window is in sight, so they cost nothing otherwise.
  const engineOn = enginePhase === 'on'
  useEffect(() => {
    if (!engineOn) return
    const sync = () => watchTraffic(document.visibilityState === 'visible')
    sync()
    document.addEventListener('visibilitychange', sync)
    return () => {
      document.removeEventListener('visibilitychange', sync)
      watchTraffic(false)
    }
  }, [engineOn])

  const marked = useRef(false)
  useEffect(() => {
    if (snap && !marked.current) {
      marked.current = true
      // After the frame with this state is on screen: the window opens on it.
      requestAnimationFrame(() => requestAnimationFrame(() => mark('servers')))
      // Load the other pages while idle, so switching to them never waits on a download.
      const idle = window.requestIdleCallback ?? ((f: () => void) => setTimeout(f, 300))
      idle(() => primeSettings(call))
      idle(() => void Promise.all([Overview, RulesPage, ActivityPage, LogsPage, SettingsPage].map((p) => p.load())))
    }
  }, [snap, call])

  const [filter, setFilter] = useState<Filter>(saved.filter)
  const [groupPick, setGroup] = useState<string | null>(saved.group)
  // A saved group that's gone shows All, and comes back if a group of that name does.
  useEffect(() => {
    const view = { page, group: groupPick, filter }
    saveView(view)
    keepView(JSON.stringify(view))
  }, [page, groupPick, filter])
  const [q, setQ] = useState('')
  const [sortDelay, setSortDelay] = useState<0 | 1 | -1>(0)
  // Which column the sort above applies to. 1 is the lowest delay, the highest download speed or A to Z first.
  const [sortBy, setSortBy] = useState<'delay' | 'speed' | 'name'>('delay')
  const [selPick, setSel] = useState<string | null>(null)
  const [multi, setMulti] = useState<Set<string>>(new Set())
  const [bulkConfirm, setBulkConfirm] = useState(false)
  const [failedConfirm, setFailedConfirm] = useState(false)

  const [asked, setAsked] = useState<Asked>(NONE_ASKED)
  const [announce, setAnnounce] = useState('')
  const [addOpen, setAddOpen] = useState(false)
  const [addSource, setAddSource] = useState<Source | undefined>()
  const rail = useRail()
  const [authFor, setAuthFor] = useState<{ id: string; name: string; then: boolean } | null>(null)
  const [trustFor, setTrustFor] = useState<{ id: string; name: string } | null>(null)
  const [cleanFor, setCleanFor] = useState<{ id: string; name: string } | null>(null)
  const [entryFor, setEntryFor] = useState<string[] | null>(null)
  const [qrFor, setQrFor] = useState<string[] | null>(null)
  const [editFor, setEditFor] = useState<{ id: string; name: string; group: string } | null>(null)
  const [groupAsk, setGroupAsk] = useState<GroupAsk | null>(null)
  const [warpFor, setWarpFor] = useState<{ server: Row; find: boolean } | null>(null)
  const [confirmRemove, setConfirmRemove] = useState<string | null>(null)
  // The same question asked with the Delete key shows in the row, where the person is looking.
  const [askedByKey, setAskedByKey] = useState(false)
  useEffect(() => {
    if (!confirmRemove && !bulkConfirm) return
    const timer = setTimeout(() => {
      setConfirmRemove(null)
      setBulkConfirm(false)
      setAnnounce('')
    }, 4000)
    return () => clearTimeout(timer)
  }, [confirmRemove, bulkConfirm])
  const subs = snap?.subs ?? []
  const [renaming, setRenaming] = useState<string | null>(null)
  const [nameDraft, setNameDraft] = useState('')
  const commitRename = (id: string, old: string) => {
    const next = nameDraft.trim()
    setRenaming(null)
    if (next && next !== old) void call({ type: 'rename_server', id, name: next }).catch(() => {})
  }
  const searchRef = useRef<HTMLInputElement>(null)
  const requests = useRef(0)
  const lastAsk = useRef({ at: 0, one: null as string | null })
  const stoppedAt = useRef(0)
  useEffect(() => {
    if (!busy && !requests.current) setAsked(NONE_ASKED)
  }, [busy])
  const listRef = useRef<ServerListHandle>(null)
  const groupsRef = useRef<HTMLDivElement>(null)

  const groups = useMemo(() => listGroups(servers, snap?.groups), [servers, snap?.groups])
  useEdges(groupsRef, groups)

  const group = groupPick && groups.some(([g]) => g === groupPick) ? groupPick : null
  const mine = openGroups(groups, subs)
  // The group servers go to when they are pasted or dropped while it's open.
  const into = page === 'servers' && group && mine.includes(group) ? group : null
  const viewTest = testOf(testingNow, group)
  const busyHere = viewTest != null
  const plan = (group && subs.find((s) => s.name === group)?.info) || null
  const inGroup = useMemo(() => (group ? servers.filter((s) => s.group === group) : servers), [servers, group])

  const sorted = useMemo(() => {
    const needle = q.trim().toLowerCase()
    let r = inGroup.filter((s) => {
      if (filter === 'working' && !(s.result === 'ok' || s.result === 'slow' || s.result === 'reachable')) return false
      if (filter === 'untested' && s.result !== 'untested') return false
      if (filter === 'failed' && !(s.result === 'failed' || s.result === 'unsupported')) return false
      if (!needle) return true
      return matchesSearch(s, needle)
    })
    if (sortBy === 'name' && sortDelay !== 0) {
      const cmp = byName(lang)
      r = [...r].sort((a, b) => cmp(a.name, b.name) * sortDelay)
    } else if (sortBy === 'speed' && sortDelay !== 0) {
      // Measured servers by speed, then servers still being measured, then the rest. The order stays fastest first
      // or slowest first, as picked, with unmeasured servers last either way.
      const tier = (s: Row) => (waitsForSpeed(asked, s) ? 1 : s.bps != null ? 0 : 2)
      r = [...r].sort((a, b) => tier(a) - tier(b) || ((b.bps ?? 0) - (a.bps ?? 0)) * sortDelay)
    } else if (sortDelay === 1) {
      // Fastest first, re-ranked as results arrive: working by delay, then servers still being tested, then the rest.
      const tier = (s: Row) => {
        if (waitsForDelay(asked, s)) return 1
        // Servers that only answered through another VPN come after those that work on their own.
        if (s.result === 'ok' || s.result === 'slow' || s.result === 'reachable') return s.via_vpn ? 2 : 0
        return s.result === 'untested' ? 3 : 4
      }
      r = [...r].sort((a, b) => tier(a) - tier(b) || (a.delay ?? 0) - (b.delay ?? 0))
      // The connected server stays on top, so it never wanders off while results come in.
      const live = enginePhase === 'on' ? r.findIndex((s) => s.id === liveId) : -1
      if (live > 0) r = [r[live], ...r.slice(0, live), ...r.slice(live + 1)]
    } else if (sortDelay === -1) {
      r = [...r].sort((a, b) => {
        if (a.delay == null && b.delay == null) return 0
        if (a.delay == null) return 1
        if (b.delay == null) return -1
        return b.delay - a.delay
      })
    }
    return r
  }, [inGroup, filter, q, sortDelay, sortBy, asked, enginePhase, liveId, lang])

  // Rows keep their place across connects, switches and state pushes, which change delays and results. The order is
  // worked out again only while a test runs, when it ends, or when the view itself changes.
  const [testsDone, setTestsDone] = useState(0)
  const order = useRef<{ key: string; ids: string[] } | null>(null)
  const rows = useMemo(() => {
    const key = `${group}|${filter}|${q}|${sortBy}|${sortDelay}|${testsDone}`
    const prev = order.current
    if (!prev || prev.key !== key || busyHere) {
      order.current = { key, ids: sorted.map((r) => r.id) }
      return sorted
    }
    const byId = new Map(inGroup.map((r) => [r.id, r]))
    const known = new Set(prev.ids)
    // Newly added servers go where the current sort puts them: right after the nearest shown row above them.
    const after = new Map<string | null, Row[]>()
    let anchor: string | null = null
    for (const r of sorted) {
      if (known.has(r.id)) anchor = r.id
      else if (after.has(anchor)) after.get(anchor)!.push(r)
      else after.set(anchor, [r])
    }
    const out: Row[] = [...(after.get(null) ?? [])]
    for (const id of prev.ids) {
      const r = byId.get(id)
      if (r) out.push(r)
      out.push(...(after.get(id) ?? []))
    }
    order.current = { key, ids: out.map((r) => r.id) }
    return out
  }, [sorted, inGroup, group, filter, q, sortBy, sortDelay, testsDone, busyHere])

  // Results changed since the rows last moved, so the shown order no longer matches the sort.
  const stale = !busyHere && sortDelay !== 0 && rows.length === sorted.length && rows.some((r, i) => r.id !== sorted[i].id)

  // Until you pick a server, the list highlights the fastest working one, the same server the sidebar would connect to.
  const sel = useMemo(() => (rows.some((r) => r.id === selPick) ? selPick : (fastestOf(rows)?.id ?? (rows.find((r) => r.id === snap?.best) ?? rows[0])?.id ?? null)), [rows, selPick, snap?.best])
  const picks = useMemo(() => (multi.size ? rows.filter((r) => multi.has(r.id)).map((r) => r.id) : []), [rows, multi])
  const shownMsg = rows.length === 0 ? t('No servers match') : t('{n} servers shown', { n: rows.length })

  const revealing = useRef<string | null>(null)
  const reveal = (id: string) => {
    revealing.current = id
    setSel(id)
  }
  useEffect(() => {
    const id = revealing.current
    if (!id || sel !== id) return
    revealing.current = null
    const n = rows.findIndex((r) => r.id === id)
    if (n >= 0) listRef.current?.reveal(n)
  })
  const openWarpSetup = (repair: string | null) => {
    const server = servers.find((s) => s.id === repair)
    if (server) return setWarpFor({ server, find: true })
    setAddSource('warp')
    setAddOpen(true)
  }
  useEffect(() => {
    setWarpFinder((name) => {
      const server = servers.find((s) => s.warp && s.name === name)
      return server && (() => setWarpFor({ server, find: true }))
    })
    return () => setWarpFinder(null)
  }, [servers])

  // The engine can change a server's settings on its own, which gives it a new id. The pick follows it.
  useEffect(() => {
    onMovedRef.current = (from, to) => {
      setSel((s) => (s === from ? to : s))
      setMulti((m) => (m.has(from) ? new Set([...m].map((x) => (x === from ? to : x))) : m))
    }
  }, [onMovedRef])

  useEffect(() => {
    onFinishRef.current = (e) => {
      // Nobody asked for a background run, so it ends without a word. The list shows its results.
      if (e.background) return
      setTestsDone((n) => n + 1)
      const one = lastAsk.current.one
      // Stopping also drops the tests that were waiting. One asked for after that carries on.
      const ended = e.cancelled ? stoppedAt.current : Date.now() - 300
      setAsked((a) => ({
        real: e.cancelled || e.kind !== 'speed' ? askedAfter(a.real, ended) : a.real,
        speed: e.cancelled || e.kind === 'speed' ? askedAfter(a.speed, ended) : a.speed,
      }))
      // The list already shows the outcome, so only screen readers hear it; a toast would cover the results.
      if (e.kind === 'speed') {
        setAnnounce(e.cancelled ? t('Speed test stopped, {ok} of {total} measured', { ok: e.ok, total: e.total }) : t('Speed test finished, {ok} of {total} measured', { ok: e.ok, total: e.total }))
        return
      }
      if (e.cancelled) {
        setAnnounce(t('{ok} of {total} answered before you stopped it.', { ok: e.ok, total: e.total }))
        return
      }
      if (one && e.total === 1) {
        const s = snap?.servers.find((x) => x.id === one)
        const name = s?.name ?? t('Server')
        setAnnounce(e.ok ? t('{name} works', { name }) : t('{name} still fails', { name }))
        return
      }
      setAnnounce(t('Test finished, {ok} of {total} work', { ok: e.ok, total: e.total }))
    }
  }, [onFinishRef, snap?.servers])

  const runImport = (source: ImportSource, to: string | null = into) => runImports([source], to)
  // Several sources are added one after another and summed up in one toast.
  const runImports = async (sources: ImportSource[], to: string | null = into) => {
    const source = sources[0]
    if (!source) return false
    const id = toast.loading(source.from === 'url' ? t('Updating subscription…') : source.from === 'v2rayn' || source.from === 'app' ? t('Reading the other app…') : t('Adding servers…'))
    const r: ImportSummary = { added: 0, duplicates: 0, skipped: [], ids: [], subscriptions: 0 }
    const groups = new Set<string | null>()
    const failed: string[] = []
    for (const s of sources) {
      try {
        const one = await call<ImportSummary>({ type: 'import', source: s, group: s.from === 'url' ? null : to }, { quiet: true })
        r.added += one.added
        r.waiting ??= one.waiting
        r.duplicates += one.duplicates
        r.skipped.push(...one.skipped)
        r.ids!.push(...(one.ids ?? []))
        r.subscriptions! += one.subscriptions ?? 0
        if (one.ids?.length) groups.add(one.group ?? null)
      } catch (e) {
        failed.push(String(e).replace(/^Error: /, ''))
      }
    }
    const auto = r.waiting && (await call<Settings>({ type: 'get_settings' }, { quiet: true }).catch(() => null))?.sub_auto_hours
    if (failed.length === sources.length) {
      const again = sources.length === 1 && source.from === 'url' && failed[0] === NEEDS_DEVICE_ID ? { label: t('Send an id and try again'), run: () => void runImport({ ...source, device_id: true }) } : undefined
      notify('error', t("Couldn't add servers"), { id, ...engineText(failed[0]), action: again })
      return false
    }
    {
      const bits = [
        r.subscriptions ? t('{n} subscriptions brought over', { n: r.subscriptions }) : '',
        r.duplicates ? t('{n} already in the list', { n: r.duplicates }) : '',
        r.skipped.length ? t('{n} skipped', { n: r.skipped.length }) : '',
        failed.length === 1 ? t("1 file couldn't be added") : failed.length ? t("{n} files couldn't be added", { n: failed.length }) : '',
      ]
        .filter(Boolean)
        .join(t(', '))
      if (r.added === 0 && r.skipped.length && !r.duplicates && !failed.length) notify('error', t('Nothing was added'), { id, ...engineText(r.skipped[0]) })
      else if (r.added === 0 && r.waiting) toast(t('Subscription saved, but it has no servers yet'), { id, description: [known(r.waiting).replace(/[.。]$/, ''), auto ? t('TunRay tries again every 5 minutes.') : ''].filter(Boolean).join('. '), duration: ERROR_MS })
      else if (r.added === 0 && failed.length) toast.error(t('Nothing was added'), { id, description: bits, duration: ERROR_MS })
      else if (r.added === 0) toast(t('Your list is up to date'), { id, description: bits || undefined })
      else if (r.skipped.length || failed.length) toast(r.added === 1 ? t('Added 1 server') : t('Added {n} servers', { n: r.added }), { id, description: bits })
      // New servers appear and start testing on screen, which says it better than a toast.
      else toast.dismiss(id)
      const ids = r.ids ?? []
      if (ids.length) {
        setPage('servers')
        setFilter('all')
        setQ('')
        // Servers that landed in different groups are shown together under All.
        setGroup(groups.size === 1 ? [...groups][0] : null)
        const s = await call<Settings>({ type: 'get_settings' }, { quiet: true }).catch(() => null)
        if (s?.test_after_import !== false) testIds(ids)
        const fresh = await call<{ servers: ServerViewLite[] }>({ type: 'get_state' }, { quiet: true }).catch(() => null)
        const ask = fresh?.servers.find((x) => ids.includes(x.id) && x.needs_auth && !x.has_auth)
        if (ask) setAuthFor({ id: ask.id, name: ask.name, then: false })
      }
    }
    return true
  }

  const importFiles = async (files: Blob[], to: string | null = into) => {
    const { configs, images: named, siblings } = importable(files.filter((f): f is File => f instanceof File))
    // A pasted screenshot arrives as a plain Blob with no file name.
    const images: Blob[] = [...named, ...files.filter((f) => !(f instanceof File) && f.type.startsWith('image/'))]
    if (!configs.length && !images.length) return false
    const sources = await Promise.all(configs.map((f) => fileSource(f, siblings)))
    if (images.length) {
      const id = toast.loading(t('Reading the QR code…'))
      try {
        const { readQrCodes } = await import('./qr')
        const codes = (await Promise.all(images.map(readQrCodes))).flat()
        if (codes.length) {
          toast.dismiss(id)
          sources.push(sourceFor(codes.join('\n')))
        } else if (!sources.length) {
          toast.error(t('No QR code found in that image'), { id, description: t('Try a sharper screenshot, or crop it closer to the code.'), duration: ERROR_MS })
          return false
        } else toast.dismiss(id)
      } catch (e) {
        notify('error', t("Couldn't read that image"), { id, ...engineText(String(e)) })
        if (!sources.length) return false
      }
    }
    return runImports(sources, to)
  }
  const importQr = (image: Blob) => importFiles([image])

  useEffect(() => {
    const k = (e: KeyboardEvent) => {
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return
      // e.code, not e.key: on a Persian or Russian layout Ctrl K reports a non-Latin letter.
      const letter = e.code.startsWith('Key') ? e.code.slice(3).toLowerCase() : ''
      const digit = /^(Digit|Numpad)\d$/.test(e.code) ? Number(e.code.slice(-1)) : NaN
      if (letter === 'k') {
        e.preventDefault()
        setPaletteOpen(!isPaletteOpen())
        return
      }
      // An open dialog keeps the keyboard to itself.
      if (addOpen || isPaletteOpen() || document.querySelector('[role="dialog"]')) return
      const n = digit
      if (n >= 1 && n <= PAGES.length) {
        e.preventDefault()
        setPage(PAGES[n - 1])
      } else if (letter === 'u') {
        e.preventDefault()
        void updateSubs(call, null)
      } else if (letter === 'f' && page === 'servers') {
        e.preventDefault()
        searchRef.current?.focus()
      } else if (letter === 't' && page === 'servers') {
        e.preventDefault()
        if (picks.length) testIds(picks)
        else if (sel) testIds([sel])
      } else if (letter === 'a' && page === 'servers' && !(e.target instanceof Element && e.target.closest('input, textarea, [contenteditable="true"]'))) {
        e.preventDefault()
        setMulti(new Set(rows.map((r) => r.id)))
        setBulkConfirm(false)
        setAnnounce(selectedText(rows.length))
      }
    }
    const paste = (e: ClipboardEvent) => {
      const el = e.target as HTMLElement | null
      if (el && (el.closest('input, textarea, [contenteditable="true"]') || addOpen || isPaletteOpen() || document.querySelector('[role="dialog"]'))) return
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
    const over = (e: DragEvent) => {
      if ([...(e.dataTransfer?.items ?? [])].some((i) => i.kind === 'file')) e.preventDefault()
    }
    // A drop anywhere counts, also on the dimmed area around Add servers. A drop the panel already took is skipped.
    const drop = (e: DragEvent) => {
      if (e.defaultPrevented) return
      const { configs, images, siblings } = importable(e.dataTransfer?.files)
      if (!configs.length && !images.length) return
      e.preventDefault()
      void importFiles([...configs, ...images, ...siblings]).then((ok) => ok && setAddOpen(false))
    }
    window.addEventListener('keydown', k)
    window.addEventListener('paste', paste)
    window.addEventListener('dragover', over)
    window.addEventListener('drop', drop)
    return () => {
      window.removeEventListener('keydown', k)
      window.removeEventListener('paste', paste)
      window.removeEventListener('dragover', over)
      window.removeEventListener('drop', drop)
    }
  })

  /** Says whether the test was asked for. */
  const testIds = (ids: string[] | null, kind: TestKind = 'real'): boolean => {
    // A test that is already running never holds up this one: the engine runs delay tests side by side, and skips
    // servers that are still waiting for theirs.
    const list = ids ?? inGroup.map((s) => s.id)
    if (!list.length) return false
    const at = Date.now()
    const which = kind === 'speed' ? 'speed' : 'real'
    setAsked((a) => ({ ...a, [which]: new Map([...a[which], ...list.map((id) => [id, at] as const)]) }))
    lastAsk.current = { at, one: list.length === 1 ? list[0] : null }
    // One server's test says nothing about the others, so the list stays in the order it has. A sort by name also
    // stays, since the numbers in the names are what you're following then.
    if (list.length > 1 && !(sortBy === 'name' && sortDelay !== 0)) {
      setSortBy(kind === 'speed' ? 'speed' : 'delay')
      setSortDelay(1)
    }
    if (kind === 'speed') setAnnounce(list.length === 1 ? t('Testing the download speed of 1 server') : t('Testing the download speed of {n} servers', { n: list.length }))
    else setAnnounce(list.length === 1 ? t('Testing 1 server') : t('Testing {n} servers', { n: list.length }))
    requests.current++
    call({ type: 'test', ids: group || ids ? list : null, kind, concurrency: null })
      .catch(() => setAsked((a) => ({ ...a, [which]: new Map([...a[which]].filter(([, t]) => t !== at)) })))
      .finally(() => {
        requests.current--
      })
    return true
  }

  const stopTest = () => {
    // The second click of a double click lands on the button that just turned into Stop.
    if (Date.now() - lastAsk.current.at < 400) return
    stoppedAt.current = Date.now()
    if (group == null) setAsked(NONE_ASKED)
    else {
      const ours = new Set(inGroup.map((s) => s.id))
      const others = (m: ReadonlyMap<string, number>) => new Map([...m].filter(([id]) => !ours.has(id)))
      setAsked((a) => ({ real: others(a.real), speed: others(a.speed) }))
    }
    void call({ type: 'cancel_test', group }).catch(() => {})
  }
  // Download speed costs traffic, so it only runs when asked: on picked servers, or on every working one in view.
  const testSpeed = (ids: string[]) => testIds(ids, 'speed')
  const speedWorkingIds = useMemo(() => workingForSpeed(inGroup, liveId), [inGroup, liveId])

  const [speedCurrent, setSpeedCurrent] = useState(false)
  const testConnectionSpeed = async () => {
    if (speedCurrent) return
    setSpeedCurrent(true)
    setAnnounce(t("Testing this connection's speed"))
    try {
      const r = await call<SpeedResult>({ type: 'speed_test_current' })
      if (r.result === 'ok') {
        toast.success(t('This connection downloads at {speed}', { speed: mbps(r.bytes_per_sec) }))
        setAnnounce(t('This connection downloads at {speed}', { speed: mbps(r.bytes_per_sec) }))
      } else {
        notify('warning', t("The speed test didn't finish"), { id: 'speed-current', lead: speedReason(r.reason) })
      }
    } catch {
      // the call already explained it
    } finally {
      setSpeedCurrent(false)
    }
  }

  // Servers whose last real test failed; the engine keeps the one you're connected to.
  const failedIds = useMemo(() => servers.filter((s) => s.result === 'failed' && s.id !== liveId).map((s) => s.id), [servers, liveId])
  const askRemoveFailed = () => {
    setPage('servers')
    setFailedConfirm(true)
  }
  const removeFailed = () => {
    if (busy || !failedIds.length) return
    void call<number>({ type: 'remove_failed' })
      .then((n) => {
        const msg = t('Removed {n} failed servers', { n })
        setAnnounce(msg)
      })
      .catch(() => {})
  }

  const connectedAt = useRef(0)
  const stop = () => {
    // A double click on Connect would otherwise cancel the connect its first click started.
    if (Date.now() - connectedAt.current < 350) return
    const ids = new Set([optimistic, target, engineTarget, liveId].filter((x): x is string => x != null))
    setOptimistic(null)
    setHalt({ ids, at: Date.now() })
    void call({ type: 'disconnect' }).catch(() => setHalt(null))
  }

  useEffect(() => {
    if (!halt) return
    // An engine that stays on longer than this really is on, so the window shows it.
    const t = setTimeout(() => setHalt(null), enginePhase === 'off' ? 1500 : halt.at + 8000 - Date.now())
    return () => clearTimeout(t)
  }, [halt, enginePhase])

  const startConnect = (id: string, quiet = false, auto = false) => {
    connectedAt.current = Date.now()
    setHalt(null)
    // The app's own choice isn't a pick, so the highlight can move on if it fails.
    if (!auto) setSel(id)
    setOptimistic(id)
    void (async () => {
      if (modeOf(conn) === 'vpn' && !(await vpnServiceReady())) return setOptimistic(null)
      await call({ type: 'connect', id, auto }, { quiet })
    })().catch(() => setOptimistic(null))
  }

  const connect = (id: string, opts: { fromList?: boolean; auto?: boolean } = {}) => {
    const s = servers.find((x) => x.id === id)
    if (!s) return
    // A pick made during a switch is queued in the engine, and the latest pick wins.
    if (phase === 'connecting') {
      setSel(id)
      if (target === id) return
      startConnect(id, true)
      return
    }
    if (on && liveId === id) {
      if (opts.fromList) return
      stop()
      return
    }
    if (s.result === 'unsupported') {
      setSel(id)
      notify('warning', t("{name} can't be used yet", { name: s.name }), { lead: t('This app does not support its protocol yet.') })
      return
    }
    if (s.vpn_only && modeOf(conn) !== 'vpn') {
      setSel(id)
      notify('warning', t('OpenVPN servers work in VPN mode only'), {
        lead: t('Turn on VPN mode to use {name}. App ports and Whole PC run through Xray, which can\'t carry OpenVPN.', { name: s.name }),
        action: { label: t('Use VPN mode'), run: () => void setModeRef.current('vpn') },
      })
      return
    }
    if (s.needs_auth && !s.has_auth) {
      setSel(id)
      setAuthFor({ id, name: s.name, then: true })
      return
    }
    startConnect(id, false, opts.auto)
  }

  // The engine has taken over (or finished) once it reports this server; a stuck pick clears itself.
  useEffect(() => {
    if (!optimistic) return
    if ((enginePhase === 'connecting' && engineTarget === optimistic) || (enginePhase === 'on' && liveId === optimistic)) return setOptimistic(null)
    const t = setTimeout(() => setOptimistic(null), 30000)
    return () => clearTimeout(t)
  }, [optimistic, enginePhase, engineTarget, liveId])

  // A share action on a server that's part of a selection covers the whole selection, like the speed test does.
  const sharePicks = (id: string) => (picks.length > 1 && picks.includes(id) ? picks : [id])

  /** Picks the row after the ones about to go, so the list stays where it was. */
  const moveOff = (gone: Set<string>) => {
    const at = rows.findIndex((r) => r.id === sel)
    if (at < 0 || !gone.has(rows[at].id)) return
    const next = rows.slice(at).find((r) => !gone.has(r.id)) ?? rows.slice(0, at).findLast((r) => !gone.has(r.id))
    setSel(next?.id ?? null)
  }

  const removePicked = () => {
    if (!bulkConfirm) {
      setConfirmRemove(null)
      setBulkConfirm(true)
      return
    }
    removeAllPicked()
  }

  const removeAllPicked = () => {
    // The connected server is kept: removing it would drop the connection as a side effect.
    const ids = picks.filter((id) => id !== liveId)
    const kept = ids.length < picks.length
    setBulkConfirm(false)
    setMulti(new Set())
    if (kept) toast(t('Kept the server you are connected to'), { description: t('Disconnect first to remove it.'), duration: 3000 })
    if (!ids.length) return
    moveOff(new Set(ids))
    void call({ type: 'remove', ids }).then(() => setAnnounce(ids.length === 1 ? t('Removed {name}', { name: byId.get(ids[0])?.name ?? '' }) : t('Removed {n} servers', { n: ids.length })))
  }

  // Removing the live server disconnects, so it asks first instead of doing it silently.
  const removeOne = (id: string) => {
    const name = servers.find((x) => x.id === id)?.name
    const go = () => {
      moveOff(new Set([id]))
      void call({ type: 'remove', ids: [id] }).then(() => setAnnounce(name ? t('Removed {name}', { name }) : t('Removed the server')))
    }
    if (id !== liveId) return go()
    toast(t('You are connected to {name}', { name: name ?? '' }), {
      description: t('Removing it disconnects you.'),
      action: { label: t('Disconnect and remove'), onClick: go },
      duration: DECIDE_MS,
    })
  }

  const remove = (id: string, byKey = false) => {
    // The live server's own question comes at once.
    if (id !== liveId && confirmRemove !== id) {
      setBulkConfirm(false)
      setAskedByKey(byKey)
      setConfirmRemove(id)
      return
    }
    setConfirmRemove(null)
    removeOne(id)
  }

  const typed = useRef('')
  const typedAt = useRef(0)
  // Where a Shift selection started.
  const anchor = useRef<string | null>(null)
  const clearPicks = () => {
    setMulti(new Set())
    setBulkConfirm(false)
    anchor.current = null
    setAnnounce(t('Selection cleared'))
  }
  const pickRange = (from: string, to: string) => {
    const [a, b] = [from, to].map((id) => rows.findIndex((r) => r.id === id)).sort((x, y) => x - y)
    if (a < 0) return
    const next = new Set(rows.slice(a, b + 1).map((r) => r.id))
    setMulti(next)
    setAnnounce(selectedText(next.size))
  }
  const rangeStart = (from: string) => {
    if (!anchor.current || !rows.some((r) => r.id === anchor.current)) anchor.current = from
    return anchor.current
  }
  /** The box at the start of a row, or a Shift click on it, which takes every row up to it. */
  const checkRow = (id: string, range: boolean) => {
    if (range && anchor.current && rows.some((r) => r.id === anchor.current)) pickRange(anchor.current, id)
    else {
      togglePick(id, false)
      anchor.current = id
    }
    setBulkConfirm(false)
  }
  const allPicked = picks.length > 0 && picks.length === rows.length
  const pickAll = () => {
    if (allPicked) return clearPicks()
    setMulti(new Set(rows.map((r) => r.id)))
    setBulkConfirm(false)
    setAnnounce(selectedText(rows.length))
  }
  const moved = (n: number, to: string) => {
    clearPicks()
    const text = n === 1 ? t('Moved to {group}', { group: to }) : t('Moved {n} servers to {group}', { n, group: to })
    toast(text, { duration: 2500 })
    setAnnounce(text)
  }
  /** Moves servers to a group, or asks for the name of a new one. */
  const moveTo = (ids: string[], to?: string) => {
    if (!to) return setGroupAsk({ ids })
    void call({ type: 'move_servers', ids, group: to }).then(() => moved(ids.length, to)).catch(() => {})
  }
  const removeGroup = (name: string) => {
    const go = () => void call({ type: 'remove_group', name }).then(() => setAnnounce(t('Removed {name}', { name }))).catch(() => {})
    const on = servers.find((s) => s.id === liveId && s.group === name)
    if (!on) return go()
    toast(t('You are connected to {name}', { name: on.name }), {
      description: t('Removing it disconnects you.'),
      action: { label: t('Disconnect and remove'), onClick: go },
      duration: DECIDE_MS,
    })
  }
  const pickRow = (id: string, mods: { toggle: boolean; range: boolean }) => {
    if (mods.range && sel) pickRange(rangeStart(sel), id)
    else {
      if (mods.toggle) togglePick(id)
      else if (multi.size) setMulti(new Set())
      anchor.current = id
    }
    setBulkConfirm(false)
    setSel(id)
  }
  /** `withRow`: a Ctrl click also takes the highlighted row, as in any list. */
  const togglePick = (id: string, withRow = true) => {
    const next = new Set(multi.size ? multi : withRow && sel && sel !== id ? [sel] : [])
    if (!next.delete(id)) next.add(id)
    setMulti(next)
    setAnnounce(selectedText(next.size))
  }
  const onKey = (e: React.KeyboardEvent) => {
    const ids = rows.map((r) => r.id)
    const i = sel ? ids.indexOf(sel) : -1
    let n = -1
    if (e.key === 'ArrowDown') n = Math.min(ids.length - 1, i + 1)
    else if (e.key === 'ArrowUp') n = Math.max(0, i - 1)
    else if (e.key === 'Home') n = 0
    else if (e.key === 'End') n = ids.length - 1
    else if (e.key === 'PageDown') n = Math.min(ids.length - 1, i + (listRef.current?.pageSize() ?? 1))
    else if (e.key === 'PageUp') n = Math.max(0, i - (listRef.current?.pageSize() ?? 1))
    else if (e.key === ' ' && sel) {
      e.preventDefault()
      togglePick(sel)
      setBulkConfirm(false)
      anchor.current = sel
    }
    else if (e.key === 'Escape' && multi.size) clearPicks()
    else if (e.key === 'Delete' || (SYSTEM === 'macos' && e.key === 'Backspace')) {
      // A held key repeats, and must not count as the second press that confirms.
      if (e.repeat) return
      if (i >= 0) listRef.current?.reveal(i)
      if (picks.length) {
        const going = picks.filter((id) => id !== liveId)
        if (!bulkConfirm) setAnnounce(going.length === 1 ? t('Press Delete again to remove {name}', { name: byId.get(going[0])?.name ?? '' }) : t('Press Delete again to remove {n} servers', { n: going.length }))
        removePicked()
      } else if (cur) {
        if (cur.id !== liveId && confirmRemove !== cur.id) setAnnounce(t('Press Delete again to remove {name}', { name: cur.name }))
        remove(cur.id, true)
      }
    }
    else if (e.key === 'Enter' && sel) connect(sel, { fromList: true })
    else if (e.key === 'F2' && cur) {
      e.preventDefault()
      setNameDraft(cur.name)
      setRenaming(cur.id)
    } else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey && /\S/.test(e.key)) {
      const now = Date.now()
      typed.current = now - typedAt.current < 800 ? typed.current + e.key.toLowerCase() : e.key.toLowerCase()
      typedAt.current = now
      const hit = rows.findIndex((r) => r.name.toLowerCase().startsWith(typed.current))
      if (hit >= 0) n = hit
    }
    if (n >= 0) {
      e.preventDefault()
      if (e.shiftKey && sel && e.key.length > 1) {
        pickRange(rangeStart(sel), ids[n])
        setBulkConfirm(false)
      } else anchor.current = null
      setSel(ids[n])
      listRef.current?.reveal(n)
    }
  }

  const counts = useMemo(() => {
    const n: Record<Filter, number> = { all: inGroup.length, working: 0, untested: 0, failed: 0 }
    for (const s of inGroup) {
      if (s.result === 'ok' || s.result === 'slow' || s.result === 'reachable') n.working++
      else if (s.result === 'untested') n.untested++
      else n.failed++
    }
    return n
  }, [inGroup])

  const byId = useMemo(() => new Map(servers.map((s) => [s.id, s])), [servers])
  const cur = sel ? byId.get(sel) : undefined
  const live = liveId ? byId.get(liveId) : undefined
  const tgt = target ? byId.get(target) : undefined
  const switching = phase === 'connecting' && live != null

  const [changingIp, setChangingIp] = useState(false)
  const [warpIp, setWarpIp] = useState<string | null>(null)
  // Any reconnect can change the address, so the shown one only holds until the next.
  useEffect(() => {
    if (phase !== 'on') setWarpIp(null)
  }, [phase])
  const newWarpIp = async () => {
    if (changingIp) return
    setChangingIp(true)
    setAnnounce(t('Getting a new IP address'))
    try {
      const r = await call<NewIp>({ type: 'new_warp_ip' })
      const id = 'new-ip'
      if (r.result === 'changed') {
        setWarpIp(r.ip)
        const title = t('New IP address: {ip}', { ip: r.ip })
        const country = countryName(r.country)
        toast.success(title, { id, description: [country && t('Sites see {country}', { country }), r.before && t('Before: {ip}', { ip: r.before })].filter(Boolean).join(' · ') })
        setAnnounce(title)
      } else if (r.result === 'same') {
        setWarpIp(r.ip)
        notify('info', t('WARP gave the same IP address again'), { id, lead: t('It has only a few for each country. Try again in a moment.') })
      } else if (r.result === 'unread') {
        notify('warning', t("Reconnected, but the new IP address couldn't be checked"), { id })
      } else if (r.result === 'varies') {
        const steady = servers.find((s) => s.warp?.http2 && s.result !== 'failed')
        notify('info', t('WARP WireGuard changes your IP address by itself'), {
          id,
          lead: t('Sites can see another one on each new connection. WARP HTTP/2 keeps one until you change it.'),
          action: steady && { label: t('Switch to {name}', { name: steady.name }), run: () => connect(steady.id) },
        })
      }
    } catch {
      // the call already explained it
    } finally {
      setChangingIp(false)
    }
  }
  const newIp = live?.warp && (on || changingIp) ? { running: changingIp, ip: conn?.exit?.ip ?? warpIp, run: () => void newWarpIp() } : undefined
  const protectedNow = on || switching
  const speedRun = viewTest?.kind === 'speed' || inGroup.some((s) => waitsForSpeed(asked, s))
  const isTesting = (s: Row) => waitsForDelay(asked, s)
  const isSpeedTesting = (s: Row) => waitsForSpeed(asked, s)
  const viewTesting = group ? busyHere : busy && inGroup.some((s) => isTesting(s) || isSpeedTesting(s))
  // The speed column shows once any server has been measured, or while a speed test runs.
  const anySpeed = useMemo(() => servers.some((s) => s.speed), [servers])
  const showSpeed = speedRun || anySpeed

  const conflicts = snap?.conflicts ?? []
  const otherVpn = conflicts.find((c) => c.kind === 'vpn_adapter')?.name ?? null
  const picked = selPick ? byId.get(selPick) : undefined
  const fastestWorking = useMemo(() => fastestOf(servers), [servers])
  // The highlighted row is what Connect uses; the rest only covers an empty or filtered-out list.
  const chosen = cur ?? picked ?? fastestWorking
  const errorCount = useMemo(() => logs.filter((l) => l.level === 'error').length, [logs])
  // Whole PC first, then leaving VPN mode, so the reconnect after it already has the right ports.
  const setMode = async (m: Mode) => {
    // Leaving VPN mode would lift the kill switch's block, so that takes a Disconnect first.
    if (conn?.blocked && m !== 'vpn') return void toast.warning(t('Disconnect first to change the mode.'))
    try {
      if (m === 'vpn') return void (await turnOnVpn(call, on ? liveId : null))
      if ((conn?.system_proxy ?? false) !== (m === 'system')) await call({ type: 'set_system_proxy', enabled: m === 'system' })
      if (conn?.vpn_mode) await call({ type: 'set_vpn_mode', enabled: false })
    } catch {
      // the call already explained it
    }
  }
  const connectNow = useRef(connect)
  connectNow.current = connect
  const bestOther = useRef<(name: string) => Row | undefined>(() => undefined)
  bestOther.current = (name) => fastestOf(servers, name)
  useEffect(() => {
    setNextBest((name) => {
      if (!bestOther.current(name)) return
      return () => {
        const s = bestOther.current(name)
        if (s) connectNow.current(s.id, { auto: true })
      }
    })
    return () => setNextBest(null)
  }, [])
  const stopNow = useRef(stop)
  stopNow.current = stop
  useEffect(() => {
    setDisconnect(() => stopNow.current())
    return () => setDisconnect(null)
  }, [])
  const planNow = useRef<(name: string) => string | undefined>(() => undefined)
  planNow.current = (name) => {
    // Two providers can use the same server name, so every group that has it must be over.
    const infos = [...new Set(servers.filter((x) => x.name === name).map((x) => x.group))].map((g) => subs.find((s) => s.name === g)?.info)
    const ended = (i: (typeof infos)[number]) => !!i?.expire && i.expire * 1000 < Date.now()
    const used = (i: (typeof infos)[number]) => !!i?.total && (i.upload ?? 0) + (i.download ?? 0) >= i.total
    const info = infos.length && infos.every((i) => ended(i) || used(i)) ? infos[0] : undefined
    if (info?.expire && ended(info)) return t('This plan ended on {date}. Renew it with your provider.', { date: new Date(info.expire * 1000).toLocaleDateString(getLang(), { numberingSystem: 'latn' }) })
    if (used(info)) return t('This plan has used all its traffic. Renew it with your provider.')
  }
  useEffect(() => {
    setPlanOver((name) => planNow.current(name))
    return () => setPlanOver(null)
  }, [])
  // VPN mode picked in the tray opens the window and turns it on here, so its prompts and messages show.
  const setModeRef = useRef(setMode)
  setModeRef.current = setMode
  const engineReady = link.connected && snap != null
  useEffect(() => {
    if (!engineReady) return
    const take = () => void takeTrayRequest().then((r) => {
      if (r?.type === 'vpn') void setModeRef.current('vpn')
      else if (r) connectNow.current(r.id, { auto: r.auto })
    })
    take()
    return onTrayRequest(take)
  }, [engineReady])
  const linkLost = !link.connected && snap != null
  const engineDown = !link.connected || error != null || (snap != null && !snap.core.verified)
  // A menu opened on one of several picked servers acts on all of them.
  const ctx: PageCtx = {
    chosen,
    snap,
    servers,
    activity,
    logs,
    call,
    go: setPage,
    connect: (id, opts) => connect(id, opts),
    disconnect: stop,
    testAll: () => testIds(null),
    speed: { running: speedCurrent, run: () => void testConnectionSpeed() },
    newIp,
    clearActivity,
    clearLogs,
    addServers: () => setAddOpen(true),
    engineDown,
    linkLost,
    serviceLost: conn?.vpn_service === 'lost',
    traffic,
  }
  // Then the network or the subscription is the likelier fault, so removing them all isn't offered first.
  const allFailed = !busy && !linkLost && phase === 'off' && servers.length > 1 && servers.some((x) => x.result === 'failed') && servers.every((x) => x.result === 'failed' || x.result === 'unsupported')
  const engineMsg = error ?? (snap && !snap.core.verified ? `${t('The Xray engine failed its integrity check.')} ${snap.core.error ?? ''}` : link.error ?? (snap ? t('Lost contact with the engine. What you see below may be out of date.') : t('Starting the engine…')))

  return (
    <div className={`hy${dark}${linkLost ? ' lost' : ''}`}>
      <button
        className="skip"
        onClick={() => {
          setPage('servers')
          requestAnimationFrame(() => listRef.current?.focus())
        }}
      >
        {t('Skip to servers')}
      </button>
      <style>{CSS}</style>
      <Toaster
        theme={theme}
        position="bottom-center"
        dir={getLang() === 'fa' ? 'rtl' : 'ltr'}
        visibleToasts={3}
        gap={8}
        offset={picks.length ? 72 : 24}
        duration={3200}
        closeButton
        icons={{
          success: <CheckCircle2 size={16} />,
          error: <XCircle size={16} />,
          warning: <AlertTriangle size={16} />,
          info: <Info size={16} />,
          loading: <Loader2 size={16} className="animate-spin" />,
        }}
        toastOptions={{ unstyled: true, closeButtonAriaLabel: t('Close'), classNames: { toast: 'tt', title: 'tt-title', description: 'tt-desc', actionButton: 'tt-act', cancelButton: 'tt-cancel', closeButton: 'tt-close', icon: 'tt-icon', content: 'tt-body' } }}
      />
      <aside className={`side${rail ? ' rail' : ''}`} aria-label={t('Sidebar')}>
        <div className="brand">
          <img src={logo} alt="" width={28} height={28} aria-hidden />
          <span className="wm" aria-hidden>
            TunRay
          </span>
          {kind === 'demo' && <span className="demo">{t('Demo data')}</span>}
          <UpdatePill />
        </div>
        <Tooltip>
          <TooltipTrigger render={<button className="cmdk-btn" aria-keyshortcuts={ariaKeys('Control+K')} onClick={() => setPaletteOpen(true)} />}>
            <Search size={14} aria-hidden />
            <span>{t('Search or command')}</span>
          </TooltipTrigger>
          <TooltipContent side="bottom">
            {t('Find a server, a page or an action')} <bdi className="tip-key">{keys('Ctrl K')}</bdi>
          </TooltipContent>
        </Tooltip>
        <nav aria-label={t('Main')}>
          <button className="nav" aria-current={page === 'overview' ? 'page' : undefined} onClick={() => setPage('overview')}>
            <LayoutDashboard />
            {t('Overview')}
          </button>
          {/* Coming back from another page keeps the group. The rail hides the groups, so there it never changes it. */}
          <button className="nav" aria-current={page === 'servers' && (rail || group == null) ? 'page' : undefined} onClick={() => (page === 'servers' && !rail ? setGroup(null) : setPage('servers'))}>
            <ServerStackIcon aria-hidden />
            {t('Servers')}
            <span className="cnt">{servers.length}</span>
          </button>
          {groups.length > 0 && <div className="nav-groups" ref={groupsRef}>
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
                  {mine.includes(g) && (
                    <DropdownMenu>
                      <DropdownMenuTrigger render={<button className="sub-upd" disabled={engineDown} aria-label={t('More for {name}', { name: g })} />}>
                        <MoreHorizontal size={14} />
                      </DropdownMenuTrigger>
                      <DropdownMenuContent className={`hy-menu${dark}`} align="start">
                        <DropdownMenuItem
                          onClick={() => {
                            setPage('servers')
                            setGroup(g)
                            setAddOpen(true)
                          }}
                        >
                          <Plus size={14} /> {t('Add servers here')}
                        </DropdownMenuItem>
                        <DropdownMenuItem onClick={() => setGroupAsk({ rename: g })}>
                          <Pencil size={14} /> {t('Rename')}
                        </DropdownMenuItem>
                        <DropdownMenuSeparator />
                        <RemoveGroup empty={n === 0} onRemove={() => removeGroup(g)} />
                      </DropdownMenuContent>
                    </DropdownMenu>
                  )}
                </div>
              )
            })}
          </div>}
          {!rail && (
            <button className="nav sub nav-new" disabled={engineDown} onClick={() => setGroupAsk({})}>
              <FolderPlus />
              {t('New group')}
            </button>
          )}
          <button className="nav" aria-current={page === 'rules' ? 'page' : undefined} onClick={() => setPage('rules')}>
            <ArrowsRightLeftIcon aria-hidden />
            {t('Rules')}
            {(snap?.rule_count ?? 0) > 0 && snap?.routing_mode !== 'global' && <span className="cnt">{snap?.rule_count}</span>}
            {snap?.routing_mode === 'global' && <span className="cnt" title={rail ? t('Global') : undefined}>{rail ? <Globe aria-label={t('Global')} /> : t('Global')}</span>}
          </button>
          <button className="nav" aria-current={page === 'activity' ? 'page' : undefined} onClick={() => setPage('activity')}>
            <SignalIcon aria-hidden />
            {t('Activity')}
            {activity.size > 0 && <span className="cnt">{activity.size}</span>}
          </button>
          <button className="nav" aria-current={page === 'logs' ? 'page' : undefined} onClick={() => setPage('logs')}>
            <ScrollText />
            {t('Logs')}
            {errorCount > 0 && <span className="cnt err" aria-label={t('Errors: {n}', { n: errorCount })}>{errorCount}</span>}
          </button>
          <button className="nav" aria-current={page === 'settings' ? 'page' : undefined} onClick={() => setPage('settings')}>
            <Cog6ToothIcon aria-hidden />
            {t('Settings')}
          </button>
        </nav>
        <ConnModule
          phase={phase}
          switching={switching}
          server={phase === 'on' || switching ? live : phase === 'connecting' ? tgt : chosen}
          verifiedMs={live?.delay ?? conn?.verified_ms}
          since={conn?.since}
          mode={modeOf(conn)}
          conflicts={conflicts}
          disabled={engineDown}
          linkLost={ctx.linkLost}
          serviceLost={ctx.serviceLost}
          blocked={conn?.blocked}
          retrying={conn?.retrying}
          gaveUp={conn?.gave_up}
          stage={conn?.stage}
          compact={page === 'overview'}
          rail={rail}
          traffic={traffic}
          newIp={newIp}
          onConnect={() => {
            const target = chosen
            if (target) connect(target.id, { auto: target.id !== selPick && !target.by_hand })
          }}
          onDisconnect={stop}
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
            {servers.length > 0 && (
              <div className="sub">
                {t('{n} servers, {working} working, {failed} failed', { n: inGroup.length, working: counts.working, failed: counts.failed })}
              </div>
            )}
          </div>
          <div style={{ flex: 1 }} />
          <label className="search" hidden={!servers.length}>
            <Search size={15} aria-hidden />
            <input ref={searchRef} aria-keyshortcuts={ariaKeys('Control+F')} title={q ? undefined : keys('Ctrl F')} value={q} onChange={(e) => setQ(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQ('')} placeholder={t('Search servers')} aria-label={t('Search servers')} />
            {q && (
              <>
                <span className="search-n" aria-hidden>
                  {rows.length}
                </span>
                <button type="button" className="field-clear" aria-label={t('Clear search')} onClick={() => (setQ(''), searchRef.current?.focus())}>
                  <X size={12} />
                </button>
              </>
            )}
          </label>
          <span id="hy-test-status" className="sr-only" aria-live="polite">
            {announce}
          </span>
          <span className="sr-only" aria-live="polite">
            {shownMsg}
          </span>
          {servers.length > 0 && (
            <>
          {/* A group shows its own test only. Under All, more servers can join the run, so both buttons can show. */}
          {!viewTesting && (
            <Tooltip>
              <TooltipTrigger render={<button className={`btn ghost test${viewTest ? ' also' : ''}`} aria-label={group ? t('Test group') : t('Test all')} onClick={() => !engineDown && testIds(null)} aria-disabled={engineDown || inGroup.length === 0} aria-describedby="hy-test-status" />}>
                <Play size={15} aria-hidden />
                <span className="lbl">{group ? t('Test group') : t('Test all')}</span>
              </TooltipTrigger>
              <TooltipContent>{t('Real delay test through Xray for every server shown')}</TooltipContent>
            </Tooltip>
          )}
          {viewTest && (
            <Tooltip>
              <TooltipTrigger render={<button className="btn ghost test busy" onClick={() => !engineDown && stopTest()} aria-disabled={engineDown} aria-describedby="hy-test-status" />}>
                <Square size={13} aria-hidden />
                  <span className="num">{t('{done} of {total}', { done: viewTest.done, total: viewTest.total })}</span>
                  <span className="track" aria-hidden>
                    <i style={{ width: `${viewTest.total ? (viewTest.done / viewTest.total) * 100 : 0}%` }} />
                  </span>
              </TooltipTrigger>
              <TooltipContent>{viewTest.background ? t('Stop the background retest') : t('Stop the test')}</TooltipContent>
            </Tooltip>
          )}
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
            <TooltipContent>
              {subs.length ? (
                <>
                  {t('Download your subscriptions again')} <bdi className="tip-key">{keys('Ctrl U')}</bdi>
                </>
              ) : (
                t('Add a subscription to keep servers up to date')
              )}
            </TooltipContent>
          </Tooltip>
            </>
          )}
          <Tooltip>
            <TooltipTrigger render={<button className="btn ghost" aria-keyshortcuts={ariaKeys('Control+V')} onClick={() => !engineDown && setAddOpen(true)} aria-disabled={engineDown} />}>
              <Plus size={15} aria-hidden />
              {t('Add servers')}
            </TooltipTrigger>
            <TooltipContent>
              {t('Paste links, add a subscription or import from v2rayN')} <bdi className="tip-key">{keys('Ctrl V')}</bdi>
            </TooltipContent>
          </Tooltip>
        </header>

        {servers.length === 0 && snap ? (
          <FirstRun
            home={snap.home_country ?? null}
            call={call}
            onImport={async (s) => {
              const ok = await runImport(s)
              // The list takes the place of the field, and the focus with it.
              if (ok) setTimeout(() => document.activeElement === document.body && document.querySelector<HTMLElement>('.list[role=listbox]')?.focus({ preventScroll: true }), 100)
              return ok
            }}
            onImage={(image) => void importQr(image)}
            onPick={(src) => {
              setAddSource(src)
              setAddOpen(true)
            }}
          />
        ) : (
          <>
            {plan && (
              <div className="plan">
                <Usage info={plan} />
                {plan.support_url && planEnds(plan) && (
                  <button className="btn link inline" onClick={() => openLink(plan.support_url!)}>
                    {t('Provider support')}
                  </button>
                )}
              </div>
            )}
            {snap?.no_udp && (
              <div className="all-failed" role="status">
                <AlertTriangle size={16} aria-hidden />
                <span>
                  <b>{t('UDP is not getting through on this network.')}</b>{' '}
                  {snap.only_udp ? t('All your servers need it. Set up WARP, which can also use TCP, or add a server that connects over TCP.') : t('TunRay uses your servers that connect over TCP first and tries the others again later.')}
                </span>
              </div>
            )}
            {allFailed && !snap?.no_udp && (
              <div className="all-failed" role="status">
                <AlertTriangle size={16} aria-hidden />
                <span>
                  <b>{t('None of your servers answered.')}</b> {subs.length ? t('Your network may be blocking them, or your subscription is out of date.') : t('Your network may be blocking them, or they are offline.')}
                </span>
                <div className="af-acts">
                  {subs.length > 0 && (
                    <button className="btn ghost small" aria-disabled={engineDown} onClick={() => !engineDown && void updateSubs(call, null)}>
                      {t('Update subscriptions')}
                    </button>
                  )}
                  <button className="btn ghost small" aria-disabled={engineDown} onClick={() => !engineDown && testIds(null)}>
                    {t('Test again')}
                  </button>
                  <button
                    className="btn ghost small"
                    aria-disabled={engineDown}
                    onClick={() => {
                      if (engineDown) return
                      setAddSource('warp')
                      setAddOpen(true)
                    }}
                  >
                    {t('Set up WARP')}
                  </button>
                </div>
              </div>
            )}
            <div className="row2">
              <Tabs
                label={t('Show servers')}
                value={filter}
                onChange={setFilter}
                items={FILTERS.map((f) => ({ value: f, label: LABEL[f], count: counts[f], tone: f === 'failed' ? ('error' as const) : undefined }))}
              />
              {rail && groups.length > 0 && (
                <Picker className="group-pick" aria-label={t('Group')} value={group ?? ''} onChange={(g) => setGroup(g || null)} items={[{ value: '', label: t('All groups'), meta: servers.length }, ...groups.map(([g, n]) => ({ value: g, label: g, meta: n }))]} />
              )}
              {speedWorkingIds.length > 0 && !speedRun && (
                <Tooltip>
                  <TooltipTrigger render={<button className="speed-all" aria-label={t('Test speed of {n} working', { n: speedWorkingIds.length })} aria-disabled={engineDown} onClick={() => !engineDown && testSpeed(speedWorkingIds)} />}>
                    <CircleGauge size={14} aria-hidden />
                    {/* The count stays in view when a narrow window cuts the words short. */}
                    <span className="lbl">{t('Test speed of working')}</span>
                    <span className="n">{speedWorkingIds.length}</span>
                  </TooltipTrigger>
                  <TooltipContent>{t('Downloads through each working server, one at a time. It counts against your data plan.')}</TooltipContent>
                </Tooltip>
              )}
              {failedIds.length > 0 && !busy && (!allFailed || failedConfirm) && (
                <Popover open={failedConfirm} onOpenChange={setFailedConfirm}>
                  <PopoverTrigger
                    render={
                      <button className="clean-btn" aria-disabled={engineDown} aria-label={failedIds.length === 1 ? t('Remove 1 failed server') : t('Remove {n} failed servers', { n: failedIds.length })}>
                        <Trash2 size={14} aria-hidden />
                        {failedIds.length === 1 ? t('Remove 1 failed') : t('Remove {n} failed', { n: failedIds.length })}
                      </button>
                    }
                  />
                  <PopoverContent align="end" sideOffset={8} className={`hy-dlg clean-pop${dark}`}>
                    <PopoverTitle className="clean-pop-t">
                      {failedIds.length === 1 ? t('Remove 1 failed server?') : group ? t('Remove {n} failed servers from every group?', { n: failedIds.length }) : t('Remove {n} failed servers?', { n: failedIds.length })}
                    </PopoverTitle>
                    <ul className="clean-pop-list">
                      {failedIds.slice(0, 4).map((id) => {
                        const sv = servers.find((x) => x.id === id)
                        return (
                          <li key={id}>
                            <span className="clean-dot" aria-hidden />
                            <span className="clean-name">{sv?.name ?? id}</span>
                            <small>{sv?.group}</small>
                          </li>
                        )
                      })}
                      {failedIds.length > 4 && <li className="clean-more">{t('and {n} more', { n: failedIds.length - 4 })}</li>}
                    </ul>
                    <PopoverDescription className="clean-pop-note">{t('Their last test failed. The server you are connected to stays, and subscription servers come back on the next update.')}</PopoverDescription>
                    <div className="dlg-foot">
                      <span style={{ flex: 1 }} />
                      <button className="btn ghost" autoFocus onClick={() => setFailedConfirm(false)}>
                        {t('Cancel')}
                      </button>
                      <button
                        className="btn danger-solid"
                        onClick={() => {
                          setFailedConfirm(false)
                          removeFailed()
                        }}
                      >
                        <Trash2 size={14} aria-hidden />
                        {t('Remove')}
                      </button>
                    </div>
                  </PopoverContent>
                </Popover>
              )}
            </div>

            <div className="body">
              <div className="listwrap">
                <div className={`thead cols${showSpeed ? ' with-speed' : ''}${picks.length ? ' picking' : ''}`}>
                  <span>
                    <button className="pick-all" disabled={!rows.length} role="checkbox" aria-checked={allPicked ? true : picks.length ? 'mixed' : false} aria-label={t('Select all servers shown')} title={t('Select all servers shown')} onClick={pickAll}>
                      <i>{allPicked ? <Check size={13} strokeWidth={3} /> : picks.length > 0 && <Minus size={13} strokeWidth={3} />}</i>
                    </button>
                    <button
                      onClick={() => (sortBy !== 'delay' ? (setSortBy('delay'), setSortDelay(1)) : setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0)))}
                      aria-label={sortBy === 'delay' && sortDelay === 1 ? t('Sort by delay: fastest first') : sortBy === 'delay' && sortDelay === -1 ? t('Sort by delay: slowest first') : t('Sort by delay: off')}
                    >
                      {t('Delay')} {sortBy !== 'delay' || sortDelay === 0 ? <ChevronsUpDown size={12} /> : sortDelay === 1 ? <ArrowUp size={12} /> : <ArrowDown size={12} />}
                    </button>
                  </span>
                  {showSpeed && (
                    <span>
                      <button
                        onClick={() => (sortBy !== 'speed' ? (setSortBy('speed'), setSortDelay(1)) : setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0)))}
                        aria-label={sortBy === 'speed' && sortDelay === 1 ? t('Sort by speed: fastest first') : sortBy === 'speed' && sortDelay === -1 ? t('Sort by speed: slowest first') : t('Sort by speed: off')}
                      >
                        {t('Speed')} {sortBy !== 'speed' || sortDelay === 0 ? <ChevronsUpDown size={12} /> : sortDelay === 1 ? <ArrowUp size={12} /> : <ArrowDown size={12} />}
                      </button>
                    </span>
                  )}
                  <span>
                    <button
                      onClick={() => (sortBy !== 'name' ? (setSortBy('name'), setSortDelay(1)) : setSortDelay((v) => (v === 0 ? 1 : v === 1 ? -1 : 0)))}
                      aria-label={sortBy === 'name' && sortDelay === 1 ? t('Sort by name: A to Z') : sortBy === 'name' && sortDelay === -1 ? t('Sort by name: Z to A') : t('Sort by name: off')}
                    >
                      {t('Server')} {sortBy !== 'name' || sortDelay === 0 ? <ChevronsUpDown size={12} /> : sortDelay === 1 ? <ArrowUp size={12} /> : <ArrowDown size={12} />}
                    </button>
                  </span>
                  <span>{t('Protocol')}</span>
                  <span className="resort-at">
                    {stale && (
                      <button className="resort" onClick={() => setTestsDone((n) => n + 1)} title={t('Results changed since the list was sorted')}>
                        {t('Re-sort')}
                      </button>
                    )}
                  </span>
                </div>
                {inGroup.length === 0 && group ? (
                  <div className="empty">
                    <FolderInput size={28} aria-hidden />
                    <div>{t('This group is empty.')}</div>
                    <button className="btn primary" disabled={engineDown} onClick={() => setAddOpen(true)}>
                      <Plus size={15} aria-hidden />
                      {t('Add servers here')}
                    </button>
                  </div>
                ) : rows.length === 0 ? (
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
                      if (!open) setMenuRow(null)
                    }}
                  >
                    <ServerList
                      ref={listRef}
                      rows={rows}
                      sel={sel}
                      multi={multi}
                      asking={askedByKey ? confirmRemove : null}
                      bulk={picks.length > 0}
                      liveId={protectedNow ? liveId : null}
                      target={phase === 'connecting' ? target : null}
                      connected={protectedNow}
                      showSpeed={showSpeed}
                      isTesting={isTesting}
                      isMeasuring={isSpeedTesting}
                      onKeyDown={onKey}
                      onMenu={(id) => {
                        setMenuRow(id)
                        // The menu first: selecting the row draws the list and the details again.
                        if (id) startTransition(() => setSel(id))
                      }}
                      pick={pickRow}
                      check={checkRow}
                      connect={(id) => connect(id, { fromList: true })}
                      stop={stop}
                    />
                    <MenuRow>
                      {(menuFor) => {
                        const menuPicks = picks.length > 1 && picks.includes(menuFor ?? '') ? picks.length : 1
                        const entryIds = menuPicks > 1 ? picks : menuFor ? [menuFor] : []
                        return (
                          <ServerMenu
                            server={menuFor ? byId.get(menuFor) : undefined}
                            live={protectedNow && liveId === menuFor}
                            connected={protectedNow}
                            busy={menuFor != null && byId.has(menuFor) && isTesting(byId.get(menuFor)!)}
                            onConnect={(id) => connect(id)}
                            onDisconnect={stop}
                            onTest={(id) => testIds(menuPicks > 1 ? picks : [id])}
                            onSpeed={(id) => testSpeed(menuPicks > 1 ? picks : [id])}
                            speedBusy={menuFor != null && byId.has(menuFor) && isSpeedTesting(byId.get(menuFor)!)}
                            picked={menuPicks}
                            onRename={(s) => {
                              setNameDraft(s.name)
                              setRenaming(s.id)
                            }}
                            onSignIn={(s) => setAuthFor({ id: s.id, name: s.name, then: false })}
                            onTrust={(s) => setTrustFor({ id: s.id, name: s.name })}
                            onCleanIp={(s) => setCleanFor({ id: s.id, name: s.name })}
                            onCopyLink={(id) => void copyLinks(call, sharePicks(id)).catch(() => {})}
                            onShowQr={(id) => setQrFor(sharePicks(id))}
                            shareCount={picks.length > 1 && picks.includes(menuFor ?? '') ? picks.filter((id) => servers.some((x) => x.id === id && canShare(x))).length : 1}
                            onEditLink={(s) => setEditFor({ id: s.id, name: s.name, group: s.group })}
                            onWarp={(server) => setWarpFor({ server, find: false })}
                            onWarpFind={(server) => setWarpFor({ server, find: true })}
                            onNewIp={newIp && !changingIp ? newIp.run : undefined}
                            onEntry={entryIds.every((id) => byId.has(id) && canHaveEntry(byId.get(id)!, servers, subs)) ? () => setEntryFor(entryIds) : undefined}
                            onShowGroup={(g) => setGroup(g)}
                            groups={mine}
                            onMove={(id, to) => moveTo(menuPicks > 1 ? picks : [id], to)}
                            onRemove={(id) => (menuPicks > 1 ? removeAllPicked() : removeOne(id))}
                            onTestAll={() => testIds(null)}
                            failedCount={busy ? 0 : failedIds.length}
                            onRemoveFailed={askRemoveFailed}
                            onAdd={() => setAddOpen(true)}
                          />
                        )
                      }}
                    </MenuRow>
                  </ContextMenu>
                )}
                {picks.length > 0 && (
                  <div className="bulk" role="toolbar" aria-label={selectedText(picks.length)}>
                    <b>{t('{n} selected', { n: picks.length })}</b>
                    <button className="btn ghost" onClick={() => testIds(picks)} aria-label={t('Test')}>
                      <Play size={14} aria-hidden />
                      <span className="bl">{t('Test')}</span>
                    </button>
                    <button className="btn ghost" onClick={() => testSpeed(picks)} aria-label={t('Speed')} title={t('Downloads through each server, one at a time.')}>
                      <CircleGauge size={14} aria-hidden />
                      <span className="bl">{t('Speed')}</span>
                    </button>
                    <DropdownMenu>
                      <DropdownMenuTrigger render={<button className="btn ghost" aria-label={t('Move to group')} />}>
                        <FolderInput size={14} aria-hidden />
                        <span className="bl">{t('Move')}</span>
                      </DropdownMenuTrigger>
                      <DropdownMenuContent className={`hy-menu move-menu${dark}`} align="center" side="top">
                        {mine.filter((g) => g !== group).map((g) => (
                          <DropdownMenuItem key={g} onClick={() => moveTo(picks, g)}>
                            <Link2 size={14} /> <Fit text={g} />
                          </DropdownMenuItem>
                        ))}
                        <DropdownMenuItem onClick={() => moveTo(picks)}>
                          <FolderPlus size={14} /> {t('New group…')}
                        </DropdownMenuItem>
                      </DropdownMenuContent>
                    </DropdownMenu>
                    <button className="btn ghost icon" onClick={() => void copyLinks(call, picks).catch(() => {})} aria-label={t('Copy links')} title={t('Copies their share links, one per line.')}>
                      <Link2 size={14} aria-hidden />
                    </button>
                    <button className={`btn ghost danger${bulkConfirm ? ' armed' : ''}`} onClick={removePicked} aria-label={bulkConfirm ? undefined : t('Remove')}>
                      <Trash2 size={14} aria-hidden />
                      {bulkConfirm ? t('Click again to remove {n}', { n: picks.length }) : <span className="bl">{t('Remove')}</span>}
                    </button>
                    <button className="btn ghost icon" onClick={clearPicks} aria-label={t('Clear selection')} title={`${t('Clear selection')} (Esc)`}>
                      <X size={14} aria-hidden />
                    </button>
                  </div>
                )}
              </div>

              <aside className="insp" aria-label={t('Server details')}>
                {cur ? (
                    <div key={cur.id} style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                      <div className="ih">
                        <FlagTile country={on && liveId === cur.id ? conn?.exit?.country : null}>
                          <Signal delay={cur.delay} result={isTesting(cur) ? 'testing' : cur.result} />
                        </FlagTile>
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
                                if (e.key === 'Enter' || e.key === 'Escape') requestAnimationFrame(() => listRef.current?.focus())
                              }}
                            />
                          ) : (
                            <h2 className="ih-name">
                              <span dir="auto" title={cur.name}>
                                {cur.name}
                              </span>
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
                          <div className="ih-sub">
                            <span className="pill" style={{ background: RES[cur.result].bg, color: RES[cur.result].fg }}>
                              {RES[cur.result].t}
                            </span>
                            <span className="sb">{cur.group}</span>
                          </div>
                        </div>
                      </div>

                      {cur.reason && (
                        <div className={`warn${on && liveId === cur.id ? ' soft' : ''}`} role="note">
                          <AlertTriangle size={16} style={{ flex: 'none', marginTop: 1 }} aria-hidden />
                          <span>{known(cur.reason).replace(/\.$/, '')}.{cur.result === 'failed' && !cur.reason.includes('(insecure=1)') ? ` ${on && liveId === cur.id ? t("The last test failed, but you're still connected. Test again, or switch if sites don't load.") : t('Update the subscription or test again before connecting.')}` : ''}</span>
                        </div>
                      )}

                      <motion.button
                        whileTap={{ scale: 0.98 }}
                        transition={SPRING}
                        className="cta"
                        onClick={() => (phase === 'connecting' && target === cur.id ? stop() : connect(cur.id))}
                        aria-disabled={(phase === 'connecting' && target !== cur.id) || engineDown || cur.result === 'unsupported'}
                        style={
                          (on && liveId === cur.id) || (phase === 'connecting' && target === cur.id)
                            ? { background: 'var(--fg-10)', color: 'var(--t1)' }
                            : cur.result === 'failed' || cur.result === 'unsupported'
                              ? { background: 'var(--fg-08)', color: 'var(--t1)', boxShadow: 'inset 0 0 0 1px var(--line2)' }
                              : { background: 'var(--accent)', color: 'var(--on-accent)' }
                        }
                      >
                        {phase === 'connecting' && target === cur.id ? <X size={16} aria-hidden /> : <Power size={16} aria-hidden />}
                        {on && liveId === cur.id ? t('Disconnect') : phase === 'connecting' && target === cur.id ? t('Cancel') : cur.result === 'failed' ? t('Try anyway') : on ? t('Switch to {name}', { name: cur.name }) : t('Connect')}
                      </motion.button>
                      {/* Always here, under Connect, so the panel doesn't jump between servers. */}
                      <button
                        className="cta cta2"
                        aria-disabled={isTesting(cur) || engineDown}
                        onClick={() => !isTesting(cur) && !engineDown && testIds([cur.id])}
                      >
                        {isTesting(cur) ? <Loader2 size={16} className="animate-spin" aria-hidden /> : <Play size={16} aria-hidden />}
                        {isTesting(cur) ? t('Testing…') : cur.result === 'untested' ? t('Test this server') : t('Test again')}
                      </button>

                      {on && liveId === cur.id && (
                        <div>
                          <div className="gh">{t('Connection')}</div>
                          <div className="grp">
                            <div className="kv">
                              <span>{t('IP address')}</span>
                              {cur.warp?.wireguard ? (
                                <span>{t('Changes by itself')}</span>
                              ) : conn?.exit ? (
                                <button type="button" className="ip-copy" title={t('Copy')} aria-label={`${t('Copy')} ${conn.exit.ip}`} onClick={() => void navigator.clipboard.writeText(conn.exit!.ip).then(() => toast(t('Copied'), { duration: 1500 }))}>
                                  <Copy size={13} aria-hidden />
                                  <bdi dir="ltr">{conn.exit.ip}</bdi>
                                </button>
                              ) : (
                                <span>—</span>
                              )}
                            </div>
                            <div className="kv"><span>{t('Country')}</span><span>{countryName(conn?.exit?.country) ?? '—'}</span></div>
                          </div>
                        </div>
                      )}

                      <div>
                        <div className="gh">{t('Performance')}</div>
                        <div className="grp">
                          <div className="kv"><span>{cur.result === 'reachable' ? t('Ping') : t('Delay')}</span><span>{cur.delay != null ? ms(cur.delay) : '—'}</span></div>
                          {cur.via_vpn && (cur.result === 'ok' || cur.result === 'slow') && <p className="via-note">{t('It only answered through the other VPN that is on, so it may not work once that VPN is off.')}</p>}
                          <div className="kv"><span>{t('TCP ping')}</span><span>{cur.pingMs != null ? ms(cur.pingMs) : '—'}</span></div>
                          <div className="kv"><span>{t('Last tested')}</span><span>{ago(cur.tested_at)}</span></div>
                          <div className="kv"><span>{t('Download speed')}</span><span>{isSpeedTesting(cur) ? t('measuring') : cur.bps != null ? mbps(cur.bps) : cur.speed ? t('failed') : '—'}</span></div>
                          {cur.speedReason && <p className="via-note">{speedReason(cur.speedReason)}</p>}
                          {cur.speed_at != null && <div className="kv"><span>{t('Speed tested')}</span><span>{ago(cur.speed_at)}</span></div>}
                        </div>
                        <button className="btn ghost small speed-btn" disabled={isSpeedTesting(cur) || engineDown || (cur.vpn_only && !(protectedNow && liveId === cur.id))} onClick={() => testSpeed([cur.id])}>
                          {isSpeedTesting(cur) ? <Loader2 size={13} className="animate-spin" aria-hidden /> : <CircleGauge size={13} aria-hidden />}
                          {isSpeedTesting(cur) ? t('Measuring…') : t('Test download speed')}
                        </button>
                      </div>
                      {cur.warp && <WarpCountry ctx={ctx} />}
                      {!cur.vpn_only && <ServicesCheck key={cur.id} id={cur.id} call={call} disabled={engineDown} />}
                      <div>
                        <div className="gh">{t('Configuration')}</div>
                        <div className="grp">
                          <div className="kv"><span>{t('Protocol')}</span><span>{cur.protocol}</span></div>
                          <div className="kv"><span>{t('Transport')}</span><span>{cur.transport}</span></div>
                          <div className="kv"><span>{t('Security')}</span><span>{cur.security === 'none' ? t('None') : cur.security}</span></div>
                          <div className="kv"><span>{t('Port')}</span><span>{cur.port}</span></div>
                          <div className="kv"><span>{t('Group')}</span><span>{cur.group}</span></div>
                          {cur.entry && <div className="kv"><span>{t('Entry server')}</span><span>{byId.get(cur.entry.id)?.name ?? t('removed')}</span></div>}
                          {cur.warp?.through && <div className="kv"><span>{t('Through')}</span><span>{cur.warp.through}</span></div>}
                          {cur.needs_auth && (
                            <div className="kv">
                              <span>{t('Sign-in')}</span>
                              <button className="btn ghost small" onClick={() => setAuthFor({ id: cur.id, name: cur.name, then: false })}>
                                {cur.has_auth ? t('Change') : t('Add')}
                              </button>
                            </div>
                          )}
                        </div>
                        {cur.vpn_only && <p className="only-note">{t('OpenVPN servers run in VPN mode only.')}</p>}
                        {cur.protocol === 'HTTP' && <p className="only-note">{t('HTTP proxies carry no UDP. In VPN mode, calls, games and other apps that use UDP may not work through this server.')}</p>}
                        {cur.vpn_only && otherVpn && <p className="only-note warn">{t('{name} is connected. If its firewall or kill switch is on, it blocks VPN mode and this server can\'t connect until you turn that off or disconnect it.', { name: otherVpn })}</p>}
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
        servers={servers}
        liveId={liveId}
        phase={phase}
        mode={modeOf(conn)}
        fastest={fastestWorking}
        next={chosen}
        go={setPage}
        openSetting={(id) => {
          openSettingsAt(id)
          setPage('settings')
        }}
        connect={(id, opts) => connect(id, opts)}
        disconnect={stop}
        testAll={() => testIds(null)}
        speedSelected={() => testSpeed(picks.length ? picks : sel ? [sel] : [])}
        speedCount={picks.length || (sel ? 1 : 0)}
        speedCurrent={on ? () => void testConnectionSpeed() : undefined}
        speedWorking={() => testSpeed(speedWorkingIds)}
        workingCount={speedWorkingIds.length}
        newIp={newIp && !changingIp ? newIp.run : undefined}
        busy={speedRun}
        failedCount={busy ? 0 : failedIds.length}
        removeFailed={askRemoveFailed}
        addServers={() => setAddOpen(true)}
        subCount={snap?.subs?.length ?? 0}
        updateSubs={() => void updateSubs(call, null)}
        setMode={setMode}
      />
      <AuthDialog
        server={authFor}
        call={call}
        onClose={() => setAuthFor(null)}
        onSaved={(id) => {
          const then = authFor?.then
          setAuthFor(null)
          toast.success(t('Sign-in details saved'))
          if (then) startConnect(id)
        }}
      />
      <CleanIpDialog
        server={cleanFor}
        call={call}
        onClose={() => setCleanFor(null)}
        onMoved={(id) => {
          setCleanFor(null)
          toast.success(testIds([id]) ? t('Server moved to the new address. Testing it again.') : t('Server moved to the new address.'))
        }}
      />
      <TrustDialog
        server={trustFor}
        call={call}
        onClose={() => setTrustFor(null)}
        onSaved={(id) => {
          setTrustFor(null)
          toast.success(t('Certificate trusted. Testing the server again.'))
          testIds([id])
        }}
      />
      {qrFor && (
        <Suspense fallback={null}>
          <ShareDialog ids={qrFor} call={call} onClose={() => setQrFor(null)} />
        </Suspense>
      )}
      <EditLinkDialog
        server={editFor}
        fromSub={!!editFor && subs.some((x) => x.name === editFor.group)}
        call={call}
        onClose={() => setEditFor(null)}
        onSaved={(oldId, newId) => {
          setEditFor(null)
          if (selPick === oldId) setSel(newId)
          setMulti((m) => (m.has(oldId) ? new Set([...m].map((x) => (x === oldId ? newId : x))) : m))
          toast.success(t('Link saved. Testing the server again.'))
          testIds([newId])
        }}
      />
      <WarpSettingsDialog
        server={warpFor?.server ?? null}
        find={!!warpFor?.find}
        servers={servers}
        scout={snap?.scout}
        onConnect={(id) => {
          setWarpFor(null)
          connect(id)
        }}
        call={call}
        onClose={() => setWarpFor(null)}
        onSaved={(oldId, newId) => {
          setWarpFor(null)
          if (selPick === oldId) setSel(newId)
          setMulti((m) => (m.has(oldId) ? new Set([...m].map((x) => (x === oldId ? newId : x))) : m))
          toast.success(t('WARP settings saved. Testing the server again.'))
          testIds([newId])
        }}
      />
      <AddDialog
        open={addOpen}
        onOpenChange={(v) => {
          setAddOpen(v)
          if (!v) setAddSource(undefined)
        }}
        groups={mine} into={into} initialSource={addSource} onImport={runImport} onFiles={importFiles} demo={kind === 'demo'} call={call} servers={servers} hasSubs={subs.length > 0} onConnect={connect} />
      <EntryDialog ids={entryFor} subs={subs} servers={servers} call={call} onClose={() => setEntryFor(null)} />
      <GroupDialog
        ask={groupAsk}
        call={call}
        onClose={() => setGroupAsk(null)}
        onDone={(name, ask) => {
          setGroupAsk(null)
          if (ask.ids) return moved(ask.ids.length, name)
          if (ask.rename && group !== ask.rename) return
          setPage('servers')
          setGroup(name)
        }}
      />
      <WarpSetupToast servers={servers} selected={selPick} onConnect={connect} onPick={reveal} onOpen={openWarpSetup} />
      <WhatsNew
        home={snap?.home_country ?? null}
        servers={servers}
        openSetting={(id) => {
          openSettingsAt(id)
          setPage('settings')
        }}
      />
      <UpdateOutcome call={call} engineReady={link.connected && snap != null} vpn={modeOf(conn) === 'vpn'} />
    </div>
  )
}
