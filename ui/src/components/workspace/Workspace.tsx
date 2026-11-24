import { useEffect, useMemo, useRef, useState } from 'react'
import { useHotkeys } from 'react-hotkeys-hook'
import { usePanelRef } from 'react-resizable-panels'
import { toast } from 'sonner'
import { ArrowDown, ArrowUp, Broom, ChevronDown, ClipboardPaste, Copy, FileUp, FolderInput, Gauge, Keyboard, Link2, ListFilter, Loader2, PanelBottom, PanelRight, Play, Plus, Power, QrCode, RefreshCw, Rocket, Search, Square, Trash2, X, Zap } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuShortcut, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Input } from '@/components/ui/input'
import { Kbd, KbdGroup } from '@/components/ui/kbd'
import { Progress } from '@/components/ui/progress'
import { ResizableHandle, ResizablePanel, ResizablePanelGroup } from '@/components/ui/resizable'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Separator } from '@/components/ui/separator'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { ServerDetail, type ConnState } from '@/components/connection'
import { ColumnsMenu, ServerTable, loadCols, COLS_KEY } from './ServerTable'
import { BottomPanel } from './BottomPanel'
import { GROUPS, type Server } from '@/data'
import type { ServerStore, TestKind } from '@/lib/useServers'
import { cn } from '@/lib/utils'

type Chip = 'works' | 'fast' | 'reality' | 'xhttp' | 'untested'
const CHIPS: [Chip, string][] = [
  ['works', 'Works'],
  ['fast', 'Under 150 ms'],
  ['reality', 'REALITY'],
  ['xhttp', 'XHTTP'],
  ['untested', 'Untested'],
]

export const SHORTCUTS: [string, string[]][] = [
  ['Command palette', ['Ctrl', 'K']],
  ['Connect or disconnect', ['Ctrl', 'Enter']],
  ['Connect to focused server', ['Enter']],
  ['Test selected (or all)', ['Ctrl', 'T']],
  ['Test all servers', ['Ctrl', 'Shift', 'T']],
  ['TCP ping selected (or all)', ['Ctrl', 'P']],
  ['Test, then connect to fastest', ['Ctrl', 'Shift', 'Enter']],
  ['Stop testing / clear selection', ['Esc']],
  ['Add servers from clipboard', ['Ctrl', 'V']],
  ['Find servers', ['Ctrl', 'F']],
  ['Select all', ['Ctrl', 'A']],
  ['Remove selected', ['Del']],
  ['Update subscriptions', ['F5']],
  ['Toggle log panel', ['Ctrl', 'J']],
  ['Toggle details panel', ['Ctrl', 'I']],
  ['Show shortcuts', ['?']],
]

type Props = {
  store: ServerStore
  conn: ConnState
  selected: string
  setSelected: (id: string) => void
  connectedId: string | null
  onConnect: (id: string) => void
  onToggle: () => void
  onImport: () => void
  dark: boolean
  accent: readonly number[]
}

function eta(p: { done: number; total: number; startedAt: number }) {
  if (p.done < 2) return 'estimating'
  const per = (Date.now() - p.startedAt) / p.done
  const s = Math.max(0, Math.round(((p.total - p.done) * per) / 1000))
  return s < 60 ? `about ${s} s left` : `about ${Math.round(s / 60)} min left`
}

export function Workspace({ store, conn, selected, setSelected, connectedId, onConnect, onToggle, onImport, dark, accent }: Props) {
  const { servers, testing, progress, selection, setSelection } = store
  const [query, setQuery] = useState('')
  const [group, setGroup] = useState<string>('all')
  const [chips, setChips] = useState<Set<Chip>>(new Set())
  const [visibility, setVisibility] = useState(loadCols)
  const [shortcuts, setShortcuts] = useState(false)
  const [qr, setQr] = useState<Server | null>(null)
  const [bottomTab, setBottomTab] = useState('logs')
  const [sysProxy, setSysProxy] = useState(false)
  const [tun, setTun] = useState(true)
  const [routing, setRouting] = useState('smart')
  const [updating, setUpdating] = useState(false)
  const search = useRef<HTMLInputElement>(null)
  const bottom = usePanelRef()
  const side = usePanelRef()

  useEffect(() => {
    try {
      localStorage.setItem(COLS_KEY, JSON.stringify(visibility))
    } catch {
      return
    }
  }, [visibility])

  const rows = useMemo(() => {
    const q = query.trim().toLowerCase()
    return servers.filter((s) => {
      if (group !== 'all' && s.group !== group) return false
      if (q && !`${s.name} ${s.city} ${s.country} ${s.protocol} ${s.transport} ${s.security} ${s.group}`.toLowerCase().includes(q)) return false
      if (chips.has('works') && s.result !== 'ok') return false
      if (chips.has('fast') && !(s.real != null && s.real < 150)) return false
      if (chips.has('reality') && s.security !== 'REALITY') return false
      if (chips.has('xhttp') && s.transport !== 'XHTTP') return false
      if (chips.has('untested') && s.result !== 'untested') return false
      return true
    })
  }, [servers, query, group, chips])

  const on = conn === 'on'
  const live = servers.find((s) => s.id === connectedId)
  const sel = servers.find((s) => s.id === selected)
  const scope = () => (selection.size ? [...selection] : rows.map((r) => r.id))

  const runTest = async (ids: string[], kind: TestKind) => {
    const label = kind === 'ping' ? 'TCP ping' : kind === 'speed' ? 'Speed test' : 'Delay test'
    await store.test(ids, kind)
    if (kind === 'real') {
      const done = servers.filter((s) => ids.includes(s.id))
      toast.success(`${label} finished`, { description: `${ids.length} server${ids.length > 1 ? 's' : ''} tested. Sort by Delay to see the fastest.` })
      return done
    }
    toast.success(`${label} finished`, { description: `${ids.length} server${ids.length > 1 ? 's' : ''}` })
  }

  const fastest = async () => {
    toast.info('Testing every server to find the fastest…')
    const id = await store.testAndPickFastest()
    if (!id) return toast.error('No working server found', { description: 'Update your subscription or add new servers.' })
    setSelected(id)
    onConnect(id)
    const s = store.servers.find((x) => x.id === id)
    toast.success(`Connecting to the fastest server`, { description: s ? `${s.name} in ${s.city}, ${s.real} ms` : undefined })
  }

  const removeSel = (ids: string[]) => {
    if (!ids.length) return
    store.removeMany(ids)
    toast(`Removed ${ids.length} server${ids.length > 1 ? 's' : ''}`, { action: { label: 'Undo', onClick: () => toast('Undo will restore them in the real app') } })
  }

  const copy = (ids: string[]) => {
    const text = servers
      .filter((s) => ids.includes(s.id))
      .map((s) => `${s.protocol.toLowerCase()}://…@${s.city.toLowerCase()}.example:${s.port}#${s.name}`)
      .join('\n')
    navigator.clipboard?.writeText(text).catch(() => undefined)
    toast.success(`Copied ${ids.length} share link${ids.length > 1 ? 's' : ''}`)
  }

  const updateSubs = () => {
    setUpdating(true)
    setTimeout(() => {
      setUpdating(false)
      toast.success('Subscriptions updated', { description: 'Main subscription: 0 new, 0 removed. Backup provider: 1 changed.' })
    }, 1400)
  }

  const togglePanel = (ref: ReturnType<typeof usePanelRef>) => {
    const p = ref.current
    if (!p) return
    if (p.isCollapsed()) p.expand()
    else p.collapse()
  }

  const opts = { preventDefault: true, enableOnFormTags: false } as const
  useHotkeys('mod+t', () => runTest(scope(), 'real'), opts, [selection, rows])
  useHotkeys('mod+shift+t', () => runTest(servers.map((s) => s.id), 'real'), opts, [servers])
  useHotkeys('mod+p', () => runTest(scope(), 'ping'), opts, [selection, rows])
  useHotkeys('mod+shift+enter', () => fastest(), opts, [servers])
  useHotkeys('mod+f', () => search.current?.focus(), { preventDefault: true, enableOnFormTags: true })
  useHotkeys('mod+a', () => setSelection(new Set(rows.map((r) => r.id))), opts, [rows])
  useHotkeys('delete', () => removeSel([...selection]), opts, [selection])
  useHotkeys('escape', () => (progress ? store.stop() : setSelection(new Set())), { enableOnFormTags: true }, [progress])
  useHotkeys('f5', () => updateSubs(), opts)
  useHotkeys('mod+j', () => togglePanel(bottom), opts)
  useHotkeys('mod+i', () => togglePanel(side), opts)
  useHotkeys('shift+slash', () => setShortcuts(true), opts)

  const counts = useMemo(() => ({ ok: servers.filter((s) => s.result === 'ok').length, failed: servers.filter((s) => s.result === 'failed').length }), [servers])

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex h-12 shrink-0 items-center gap-1.5 border-b px-3">
        <div className="flex">
          <Button
            onClick={onToggle}
            disabled={conn === 'connecting' || !servers.length}
            className={cn('relative rounded-r-none overflow-hidden', !on && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')}
            variant={on ? 'outline' : 'default'}
          >
            {conn === 'connecting' && <span className="shimmer absolute inset-0" aria-hidden />}
            {conn === 'connecting' ? <Loader2 className="animate-spin" /> : <Power />}
            {on ? 'Disconnect' : conn === 'connecting' ? 'Connecting' : 'Connect'}
          </Button>
          <DropdownMenu>
            <DropdownMenuTrigger render={<Button variant={on ? 'outline' : 'default'} size="icon" className={cn('rounded-l-none border-l border-l-black/15', !on && 'bg-[var(--protected)] text-black hover:bg-[var(--protected)]/90')} aria-label="More connect options" />}>
              <ChevronDown />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="start" className="w-64">
              <DropdownMenuItem onClick={fastest}><Rocket />Test and connect to fastest<DropdownMenuShortcut>Ctrl ⇧ ⏎</DropdownMenuShortcut></DropdownMenuItem>
              <DropdownMenuItem onClick={() => sel && onConnect(sel.id)} disabled={!sel}><Power />Connect to {sel?.name ?? 'selected'}<DropdownMenuShortcut>Enter</DropdownMenuShortcut></DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>

        <Separator orientation="vertical" className="mx-1.5 data-[orientation=vertical]:h-5" />

        {progress ? (
          <Button variant="outline" size="sm" onClick={store.stop}>
            <Square className="fill-current" />
            Stop
            <Kbd>Esc</Kbd>
          </Button>
        ) : (
          <div className="flex">
            <Tooltip>
              <TooltipTrigger render={<Button variant="outline" size="sm" className="rounded-r-none" onClick={() => runTest(scope(), 'real')} disabled={!servers.length} />}>
                <Play />
                Test {selection.size ? `${selection.size} selected` : 'all'}
              </TooltipTrigger>
              <TooltipContent>Real delay through Xray, handshake included. Ctrl + T</TooltipContent>
            </Tooltip>
            <DropdownMenu>
              <DropdownMenuTrigger render={<Button variant="outline" size="icon-sm" className="rounded-l-none border-l-0" aria-label="More tests" />}>
                <ChevronDown />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="start" className="w-60">
                <DropdownMenuItem onClick={() => runTest(scope(), 'real')}><Play />Delay test<DropdownMenuShortcut>Ctrl T</DropdownMenuShortcut></DropdownMenuItem>
                <DropdownMenuItem onClick={() => runTest(scope(), 'ping')}><Zap />TCP ping<DropdownMenuShortcut>Ctrl P</DropdownMenuShortcut></DropdownMenuItem>
                <DropdownMenuItem onClick={() => runTest(scope(), 'speed')}><Gauge />Download speed test</DropdownMenuItem>
                <DropdownMenuSeparator />
                <DropdownMenuItem onClick={fastest}><Rocket />Test and connect to fastest</DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        )}

        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="ghost" size="sm" />}>
            <Plus />
            Add
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-60">
            <DropdownMenuItem onClick={onImport}><ClipboardPaste />Paste links<DropdownMenuShortcut>Ctrl V</DropdownMenuShortcut></DropdownMenuItem>
            <DropdownMenuItem onClick={onImport}><Link2 />Add subscription</DropdownMenuItem>
            <DropdownMenuItem onClick={onImport}><FileUp />Import file</DropdownMenuItem>
            <DropdownMenuItem onClick={onImport}><QrCode />Scan QR code on screen</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <Tooltip>
          <TooltipTrigger render={<Button variant="ghost" size="sm" onClick={updateSubs} disabled={updating} />}>
            <RefreshCw className={cn(updating && 'animate-spin')} />
            Update
          </TooltipTrigger>
          <TooltipContent>Update all subscriptions through the proxy. F5</TooltipContent>
        </Tooltip>
        <DropdownMenu>
          <DropdownMenuTrigger render={<Button variant="ghost" size="sm" />}>
            <Broom />
            Clean up
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start" className="w-56">
            <DropdownMenuItem onClick={() => toast.success(`Removed ${store.removeFailed()} failed servers`)}><X />Remove failed servers</DropdownMenuItem>
            <DropdownMenuItem onClick={() => toast.success(`Removed ${store.removeDuplicates()} duplicates`)}><Copy />Remove duplicates</DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>

        <div className="ml-auto flex items-center gap-1">
          <div className="relative w-56">
            <Search className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground" />
            <Input ref={search} value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Find servers" className="h-8 pr-16 pl-8 text-sm" />
            <KbdGroup className="pointer-events-none absolute top-1/2 right-2 -translate-y-1/2">
              <Kbd>Ctrl</Kbd>
              <Kbd>F</Kbd>
            </KbdGroup>
          </div>
          <ColumnsMenu visibility={visibility} setVisibility={setVisibility} />
          <Tooltip>
            <TooltipTrigger render={<Button variant="ghost" size="icon-sm" onClick={() => togglePanel(bottom)} aria-label="Toggle log panel" />}>
              <PanelBottom />
            </TooltipTrigger>
            <TooltipContent>Logs and connections. Ctrl + J</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger render={<Button variant="ghost" size="icon-sm" onClick={() => togglePanel(side)} aria-label="Toggle details panel" />}>
              <PanelRight />
            </TooltipTrigger>
            <TooltipContent>Server details. Ctrl + I</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger render={<Button variant="ghost" size="icon-sm" onClick={() => setShortcuts(true)} aria-label="Keyboard shortcuts" />}>
              <Keyboard />
            </TooltipTrigger>
            <TooltipContent>Keyboard shortcuts. ?</TooltipContent>
          </Tooltip>
        </div>
      </div>

      <div className="flex h-10 shrink-0 items-center gap-2 border-b px-3">
        <Select value={group} onValueChange={(v) => setGroup(String(v))}>
          <SelectTrigger size="sm" className="h-7 w-48 text-xs">
            <span className="truncate">{group === 'all' ? `All groups (${servers.length})` : group}</span>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="all">All groups ({servers.length})</SelectItem>
            {GROUPS.map((g) => (
              <SelectItem key={g} value={g}>
                {g} ({servers.filter((s) => s.group === g).length})
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <ListFilter className="ml-1 size-3.5 text-muted-foreground" />
        {CHIPS.map(([id, label]) => {
          const active = chips.has(id)
          return (
            <button
              key={id}
              type="button"
              aria-pressed={active}
              onClick={() => {
                const n = new Set(chips)
                if (active) n.delete(id)
                else n.add(id)
                setChips(n)
              }}
              className={cn('h-6 cursor-pointer rounded-full border px-2.5 text-xs transition-colors', active ? 'border-[var(--protected)]/40 bg-[var(--protected)]/10 text-[var(--protected)]' : 'text-muted-foreground hover:bg-muted hover:text-foreground')}
            >
              {label}
            </button>
          )
        })}
        {chips.size > 0 && (
          <Button variant="ghost" size="xs" onClick={() => setChips(new Set())}>
            Clear
          </Button>
        )}
        <span className="num ml-auto text-xs text-muted-foreground">
          {rows.length === servers.length ? `${servers.length} servers` : `${rows.length} of ${servers.length}`} · <span className="text-[var(--ok)]">{counts.ok} work</span> · <span className="text-[var(--bad)]">{counts.failed} failed</span>
        </span>
      </div>

      {(progress || selection.size > 0) && (
        <div className="flex h-9 shrink-0 items-center gap-3 border-b bg-muted/40 px-3 text-xs">
          {progress ? (
            <>
              <Loader2 className="size-3.5 animate-spin text-muted-foreground" />
              <span className="num shrink-0">
                {progress.kind === 'ping' ? 'Pinging' : progress.kind === 'speed' ? 'Speed testing' : 'Testing'} {progress.done} of {progress.total}
              </span>
              <Progress value={(progress.done / progress.total) * 100} className="h-1 max-w-80" />
              <span className="shrink-0 text-muted-foreground">{eta(progress)}</span>
              <span className="ml-auto shrink-0 text-muted-foreground">Press Esc to stop</span>
            </>
          ) : (
            <>
              <Badge variant="secondary" className="num">{selection.size} selected</Badge>
              <Button variant="ghost" size="xs" onClick={() => runTest([...selection], 'real')}><Play />Test</Button>
              <Button variant="ghost" size="xs" onClick={() => runTest([...selection], 'ping')}><Zap />Ping</Button>
              <Button variant="ghost" size="xs" onClick={() => runTest([...selection], 'speed')}><Gauge />Speed</Button>
              <DropdownMenu>
                <DropdownMenuTrigger render={<Button variant="ghost" size="xs" />}>
                  <FolderInput />
                  Move to
                </DropdownMenuTrigger>
                <DropdownMenuContent>
                  {GROUPS.map((g) => (
                    <DropdownMenuItem key={g} onClick={() => { store.moveMany(selection, g); toast.success(`Moved ${selection.size} to ${g}`) }}>{g}</DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
              <Button variant="ghost" size="xs" onClick={() => copy([...selection])}><Copy />Copy links</Button>
              <Button variant="ghost" size="xs" className="text-[var(--bad)]" onClick={() => removeSel([...selection])}><Trash2 />Remove</Button>
              <Button variant="ghost" size="xs" className="ml-auto" onClick={() => setSelection(new Set())}>Clear selection <Kbd>Esc</Kbd></Button>
            </>
          )}
        </div>
      )}

      <ResizablePanelGroup orientation="vertical" className="min-h-0 flex-1">
        <ResizablePanel defaultSize="72" minSize="35">
          <ResizablePanelGroup orientation="horizontal">
            <ResizablePanel defaultSize="70" minSize="45">
              <ServerTable
                rows={rows}
                selection={selection}
                setSelection={setSelection}
                focused={selected}
                setFocused={setSelected}
                connectedId={on ? connectedId : null}
                testing={testing}
                testKind={progress?.kind ?? null}
                visibility={visibility}
                setVisibility={setVisibility}
                onConnect={onConnect}
                onTest={runTest}
                onRemove={removeSel}
                onMove={(ids, g) => { store.moveMany(ids, g); toast.success(`Moved ${ids.length} to ${g}`) }}
                onPin={store.pin}
                onCopy={copy}
                onQr={(id) => setQr(servers.find((s) => s.id === id) ?? null)}
              />
            </ResizablePanel>
            <ResizableHandle />
            <ResizablePanel panelRef={side} defaultSize="30" minSize="22" collapsible collapsedSize="0">
              <div className="h-full p-2">
                <ServerDetail
                  server={sel}
                  state={conn}
                  connectedId={connectedId}
                  testing={!!sel && testing.has(sel.id)}
                  onTest={() => sel && runTest([sel.id], 'real')}
                  onConnect={() => sel && onConnect(sel.id)}
                  dark={dark}
                  accent={accent}
                  others={servers.filter((s) => s.id !== selected).slice(0, 40).map((s) => s.loc)}
                />
              </div>
            </ResizablePanel>
          </ResizablePanelGroup>
        </ResizablePanel>
        <ResizableHandle />
        <ResizablePanel panelRef={bottom} defaultSize="28" minSize="14" collapsible collapsedSize="0">
          <BottomPanel active={on} tab={bottomTab} setTab={setBottomTab} />
        </ResizablePanel>
      </ResizablePanelGroup>

      <footer className="flex h-8 shrink-0 items-center gap-3 border-t bg-sidebar px-3 text-xs text-muted-foreground">
        <span className="flex items-center gap-1.5">
          <span className={cn('size-1.5 rounded-full', on ? 'bg-[var(--protected)]' : conn === 'connecting' ? 'bg-[var(--warn)]' : 'bg-muted-foreground')} />
          Xray 26.11.9 {on ? 'running' : conn === 'connecting' ? 'starting' : 'stopped'}
        </span>
        <Separator orientation="vertical" className="data-[orientation=vertical]:h-3.5" />
        <button type="button" className="num cursor-pointer font-mono hover:text-foreground" onClick={() => { navigator.clipboard?.writeText('127.0.0.1:10808').catch(() => undefined); toast.success('Copied 127.0.0.1:10808') }}>
          SOCKS/HTTP 127.0.0.1:10808
        </button>
        <Separator orientation="vertical" className="data-[orientation=vertical]:h-3.5" />
        <label className="flex cursor-pointer items-center gap-1.5">
          <Switch size="sm" checked={tun} onCheckedChange={(v) => { setTun(!!v); toast(v ? 'VPN mode on: every app goes through the server' : 'VPN mode off') }} />
          VPN mode (TUN)
        </label>
        <label className="flex cursor-pointer items-center gap-1.5">
          <Switch size="sm" checked={sysProxy} onCheckedChange={(v) => setSysProxy(!!v)} />
          System proxy
        </label>
        <Select value={routing} onValueChange={(v) => setRouting(String(v))}>
          <SelectTrigger size="sm" className="h-6 gap-1 border-0 bg-transparent px-1.5 text-xs shadow-none">
            <SelectValue>Routing: {routing === 'smart' ? 'Smart' : routing === 'global' ? 'Global' : 'Direct'}</SelectValue>
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="smart">Smart: local sites direct</SelectItem>
            <SelectItem value="global">Global: everything proxied</SelectItem>
            <SelectItem value="direct">Direct: nothing proxied</SelectItem>
          </SelectContent>
        </Select>
        <div className="ml-auto flex items-center gap-3">
          {on && (
            <>
              <span className="num flex items-center gap-1 font-mono"><ArrowDown className="size-3" />2.4 MB/s</span>
              <span className="num flex items-center gap-1 font-mono"><ArrowUp className="size-3" />168 KB/s</span>
              <Separator orientation="vertical" className="data-[orientation=vertical]:h-3.5" />
            </>
          )}
          <button type="button" className="cursor-pointer hover:text-foreground" onClick={() => live && runTest([live.id], 'real')}>
            {on && live ? (
              <span>
                <span className="text-foreground">{live.name}</span> · <span className="num font-mono">{live.real ?? '—'} ms</span>
              </span>
            ) : (
              'Not connected'
            )}
          </button>
        </div>
      </footer>

      <Dialog open={shortcuts} onOpenChange={setShortcuts}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>Keyboard shortcuts</DialogTitle>
            <DialogDescription>Every action has one key combination, with no clashes.</DialogDescription>
          </DialogHeader>
          <div className="flex flex-col divide-y">
            {SHORTCUTS.map(([label, keys]) => (
              <div key={label} className="flex h-9 items-center justify-between text-sm">
                <span>{label}</span>
                <KbdGroup>{keys.map((k) => <Kbd key={k}>{k}</Kbd>)}</KbdGroup>
              </div>
            ))}
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={!!qr} onOpenChange={(v) => !v && setQr(null)}>
        <DialogContent className="sm:max-w-xs">
          <DialogHeader>
            <DialogTitle>{qr?.name}</DialogTitle>
            <DialogDescription>Scan with v2rayNG, Hiddify or another client to import this server.</DialogDescription>
          </DialogHeader>
          <div className="mx-auto grid size-48 grid-cols-12 gap-0.5 rounded-lg bg-white p-3">
            {Array.from({ length: 144 }, (_, i) => (
              <span key={i} className={cn('aspect-square', (i * 7 + (qr?.port ?? 1) * 3) % 5 < 2 ? 'bg-black' : 'bg-white')} />
            ))}
          </div>
          <p className="text-center text-xs text-muted-foreground">Placeholder pattern. The real app renders a scannable QR code.</p>
        </DialogContent>
      </Dialog>
    </div>
  )
}

