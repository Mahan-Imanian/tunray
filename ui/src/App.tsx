// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import { Activity, ChevronsUpDown, House, Link2, ListTree, Moon, Palette, Plus, Route, RotateCcw, Search, Server, Settings, Sun, Waypoints, Check, PencilRuler, Power, Play } from 'lucide-react'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Breadcrumb, BreadcrumbItem, BreadcrumbList, BreadcrumbPage } from '@/components/ui/breadcrumb'
import { CommandDialog, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList, CommandSeparator, CommandShortcut, Command } from '@/components/ui/command'
import { DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuLabel, DropdownMenuSeparator, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Kbd, KbdGroup } from '@/components/ui/kbd'
import { Separator } from '@/components/ui/separator'
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupContent,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarInset,
  SidebarMenu,
  SidebarMenuBadge,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarProvider,
  SidebarTrigger,
} from '@/components/ui/sidebar'
import { TooltipProvider } from '@/components/ui/tooltip'
import { Dashboard } from '@/components/Dashboard'
import { Workspace } from '@/components/workspace/Workspace'
import { Toaster } from 'sonner'
import { ImportDialog, type ConnState } from '@/components/connection'
import { GROUPS } from '@/data'
import { useServers } from '@/lib/useServers'
import { ACCENTS, applyAppearance, readPref, writePref, type Mode } from '@/lib/appearance'
import { cn } from '@/lib/utils'

const NAV = [
  { id: 'servers', label: 'Servers', icon: Server },
  { id: 'overview', label: 'Overview', icon: House },
  { id: 'rules', label: 'Rules', icon: Route },
  { id: 'connections', label: 'Connections', icon: Waypoints, badge: '38' },
  { id: 'logs', label: 'Logs', icon: ListTree },
]


export default function App() {
  const [accentName, setAccentName] = useState(() => readPref('accent3', 'Emerald'))
  const accent = ACCENTS.find((a) => a.name === accentName) ?? ACCENTS[0]
  const [mode, setMode] = useState<Mode>(() => (readPref('mode3', 'dark') === 'light' ? 'light' : 'dark'))
  const [conn, setConn] = useState<ConnState>('on')
  const store = useServers()
  const { servers } = store
  const [selected, setSelected] = useState('de-fra-01')
  const [connectedId, setConnectedId] = useState<string | null>('de-fra-01')
  const [importOpen, setImportOpen] = useState(false)
  const [view, setView] = useState('servers')
  const [editing, setEditing] = useState(false)
  const [palette, setPalette] = useState(false)
  const [reset, setReset] = useState(0)

  useEffect(() => applyAppearance(accent, mode), [accent, mode])

  const connect = (id: string) => {
    if (conn === 'on' && connectedId === id) {
      setConn('off')
      return
    }
    setSelected(id)
    setConnectedId(id)
    setConn('connecting')
    setTimeout(() => setConn('on'), 1300)
  }
  const toggle = () => {
    if (conn === 'connecting') return
    if (conn === 'on') return setConn('off')
    if (servers.some((s) => s.id === selected)) connect(selected)
  }
  const select = (id: string) => setSelected(id)
  const setTheme = (m: Mode) => {
    setMode(m)
    writePref('mode3', m)
  }

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault()
        setPalette((p) => !p)
      }
      if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key === 'Enter') toggle()
      const tag = (e.target as HTMLElement)?.tagName
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'v' && tag !== 'INPUT' && tag !== 'TEXTAREA') setImportOpen(true)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  const current = servers.find((s) => s.id === connectedId) ?? servers.find((s) => s.id === selected)
  const run = (fn: () => void) => {
    fn()
    setPalette(false)
  }

  return (
    <TooltipProvider>
      <SidebarProvider className="h-full">
        <Sidebar variant="inset" collapsible="icon">
          <SidebarHeader>
            <SidebarMenu>
              <SidebarMenuItem>
                <SidebarMenuButton size="lg">
                  <span className="flex aspect-square size-8 items-center justify-center rounded-lg bg-sidebar-primary text-sidebar-primary-foreground">
                    <Activity className="size-4" />
                  </span>
                  <span className="grid flex-1 text-left leading-tight">
                    <span className="truncate text-sm font-semibold">TunRay</span>
                    <span className="truncate text-xs text-muted-foreground">Xray-core 26.12.31</span>
                  </span>
                </SidebarMenuButton>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarHeader>
          <SidebarContent>
            <SidebarGroup>
              <SidebarGroupContent>
                <SidebarMenu>
                  <SidebarMenuItem>
                    <SidebarMenuButton tooltip="Search" onClick={() => setPalette(true)} className="text-muted-foreground">
                      <Search />
                      <span>Search</span>
                      <KbdGroup className="ml-auto">
                        <Kbd>Ctrl</Kbd>
                        <Kbd>K</Kbd>
                      </KbdGroup>
                    </SidebarMenuButton>
                  </SidebarMenuItem>
                  {NAV.map((n) => (
                    <SidebarMenuItem key={n.label}>
                      <SidebarMenuButton isActive={view === n.id} tooltip={n.label} onClick={() => (n.id === 'servers' || n.id === 'overview') && setView(n.id)}>
                        <n.icon />
                        <span>{n.label}</span>
                      </SidebarMenuButton>
                      {n.id === 'servers' ? <SidebarMenuBadge>{servers.length}</SidebarMenuBadge> : n.badge && <SidebarMenuBadge>{n.badge}</SidebarMenuBadge>}
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>
            <SidebarGroup>
              <SidebarGroupLabel>Subscriptions</SidebarGroupLabel>
              <SidebarGroupAction title="Add subscription" onClick={() => setImportOpen(true)}>
                <Plus />
              </SidebarGroupAction>
              <SidebarGroupContent>
                <SidebarMenu>
                  {GROUPS.map((g) => (
                    <SidebarMenuItem key={g}>
                      <SidebarMenuButton tooltip={g}>
                        <Link2 />
                        <span>{g}</span>
                      </SidebarMenuButton>
                      <SidebarMenuBadge>{servers.filter((s) => s.group === g).length}</SidebarMenuBadge>
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>
          </SidebarContent>
          <SidebarFooter>
            <SidebarMenu>
              <SidebarMenuItem>
                <SidebarMenuButton tooltip="Settings">
                  <Settings />
                  <span>Settings</span>
                </SidebarMenuButton>
              </SidebarMenuItem>
              <SidebarMenuItem>
                <div
                  className={cn(
                    'relative overflow-hidden rounded-xl border p-2.5 transition-colors group-data-[collapsible=icon]:hidden',
                    conn === 'on' ? 'border-[var(--protected)]/30 bg-[var(--protected)]/[0.06]' : 'bg-background/50',
                  )}
                >
                  <div className="flex items-center gap-2.5">
                    <button
                      type="button"
                      onClick={toggle}
                      disabled={conn === 'connecting' || !current}
                      aria-label={conn === 'on' ? 'Disconnect' : 'Connect'}
                      className={cn(
                        'relative grid size-9 shrink-0 cursor-pointer place-items-center rounded-full transition-all active:scale-95 disabled:opacity-60',
                        conn === 'on' ? 'bg-[var(--protected)] text-black shadow-[0_0_0_4px_color-mix(in_oklab,var(--protected)_18%,transparent)]' : 'border bg-muted text-muted-foreground hover:text-foreground',
                      )}
                    >
                      <Power className={cn('size-4', conn === 'connecting' && 'animate-pulse')} />
                    </button>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-[13px] leading-tight font-semibold">{conn === 'on' && current ? `Connected · ${current.city}` : conn === 'connecting' ? 'Connecting…' : 'Not connected'}</div>
                      <div className="num truncate font-mono text-[11px] text-muted-foreground">{conn === 'on' && current ? `${current.name} · ${current.real ?? '–'} ms` : current ? `Next: ${current.name}` : 'Add a server first'}</div>
                    </div>
                  </div>
                </div>
                <DropdownMenu>
                  <DropdownMenuTrigger render={<SidebarMenuButton size="sm" className="mt-1 text-muted-foreground data-popup-open:bg-sidebar-accent" tooltip="Quick connect" />}>
                    <Power className="group-data-[collapsible=icon]:block hidden" />
                    <span>Quick connect</span>
                    <ChevronsUpDown className="ml-auto size-3.5" />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent side="top" align="start" className="w-60">
                    <DropdownMenuGroup>
                      <DropdownMenuLabel>Quick connect</DropdownMenuLabel>
                      {servers.filter((s) => s.result === 'ok').slice(0, 4).map((s) => (
                        <DropdownMenuItem key={s.id} onClick={() => connect(s.id)}>
                          {s.city}
                          <span className="ml-auto font-mono text-xs text-muted-foreground">{s.real ?? '–'} ms</span>
                          {s.id === connectedId && conn === 'on' && <Check className="size-3.5" />}
                        </DropdownMenuItem>
                      ))}
                    </DropdownMenuGroup>
                    <DropdownMenuSeparator />
                    <DropdownMenuItem onClick={toggle}>
                      <Power />
                      {conn === 'on' ? 'Disconnect' : 'Connect'}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              </SidebarMenuItem>
            </SidebarMenu>
          </SidebarFooter>
        </Sidebar>

        <SidebarInset className="min-h-0 overflow-hidden">
          {view === 'overview' && <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4 lg:px-6">
            <SidebarTrigger className="-ml-1" />
            <Separator orientation="vertical" className="mx-1 data-[orientation=vertical]:h-4" />
            <Breadcrumb>
              <BreadcrumbList>
                <BreadcrumbItem>
                  <BreadcrumbPage>Home</BreadcrumbPage>
                </BreadcrumbItem>
              </BreadcrumbList>
            </Breadcrumb>
            <div className="ml-auto flex items-center gap-2">
              {editing ? (
                <>
                  <Button variant="ghost" size="sm" onClick={() => setReset((r) => r + 1)}>
                    <RotateCcw />
                    Reset
                  </Button>
                  <Button size="sm" onClick={() => setEditing(false)}>
                    <Check />
                    Done
                  </Button>
                </>
              ) : (
                <Button variant="ghost" size="sm" onClick={() => setEditing(true)}>
                  <PencilRuler />
                  Customise
                </Button>
              )}
              <DropdownMenu>
                <DropdownMenuTrigger render={<Button variant="outline" size="icon-sm" aria-label="Appearance" />}>
                  <Palette />
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end" className="w-52">
                  <DropdownMenuGroup>
                    <DropdownMenuLabel>Theme</DropdownMenuLabel>
                    <DropdownMenuItem onClick={() => setTheme('dark')}>
                      <Moon /> Dark {mode === 'dark' && <Check className="ml-auto size-3.5" />}
                    </DropdownMenuItem>
                    <DropdownMenuItem onClick={() => setTheme('light')}>
                      <Sun /> Light {mode === 'light' && <Check className="ml-auto size-3.5" />}
                    </DropdownMenuItem>
                  </DropdownMenuGroup>
                  <DropdownMenuSeparator />
                  <DropdownMenuGroup>
                    <DropdownMenuLabel>Accent</DropdownMenuLabel>
                    {ACCENTS.map((a) => (
                      <DropdownMenuItem
                        key={a.name}
                        onClick={() => {
                          setAccentName(a.name)
                          writePref('accent3', a.name)
                        }}
                      >
                        <span className="size-3 rounded-full" style={{ background: mode === 'dark' ? a.dark : a.light }} />
                        {a.name}
                        {a.name === accent.name && <Check className="ml-auto size-3.5" />}
                      </DropdownMenuItem>
                    ))}
                  </DropdownMenuGroup>
                </DropdownMenuContent>
              </DropdownMenu>
              <Badge variant="outline" className="hidden gap-1.5 font-mono lg:flex">
                <span className={cn('size-1.5 rounded-full', conn === 'on' ? 'bg-[var(--protected)]' : 'bg-muted-foreground')} />
                {conn === 'on' ? 'Protected' : 'Off'}
              </Badge>
            </div>
          </header>}
          {view === 'servers' ? (
            <Workspace store={store} conn={conn} selected={selected} setSelected={setSelected} connectedId={connectedId} onConnect={connect} onToggle={toggle} onImport={() => setImportOpen(true)} dark={mode === 'dark'} accent={accent.rgb} />
          ) : (
          <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto py-4" style={{ scrollbarGutter: 'stable' }}>
            <Dashboard
              conn={conn}
              selected={selected}
              connectedId={connectedId}
              servers={servers}
              testing={store.testing}
              progress={store.progress}
              onToggle={toggle}
              onSelect={select}
              onConnect={connect}
              onTestAll={(k) => store.test(servers.map((s) => s.id), k)}
              onTestOne={(id) => store.test([id], 'real')}
              onRemove={(id) => store.removeMany([id])}
              onImport={() => setImportOpen(true)}
              editing={editing}
              setEditing={setEditing}
              resetSignal={reset}
              dark={mode === 'dark'}
              accent={accent.rgb}
            />
          </div>
          )}
        </SidebarInset>

        <CommandDialog open={palette} onOpenChange={setPalette}>
          <Command>
            <CommandInput placeholder="Search servers, countries and actions" />
            <CommandList>
              <CommandEmpty>Nothing matches.</CommandEmpty>
              <CommandGroup heading="Actions">
                <CommandItem onSelect={() => run(toggle)}>
                  <Power />
                  {conn === 'on' ? 'Disconnect' : 'Connect'}
                  <CommandShortcut>Ctrl ⏎</CommandShortcut>
                </CommandItem>
                <CommandItem onSelect={() => run(() => store.test(servers.map((s) => s.id), 'real'))}>
                  <Play />
                  Test all servers
                </CommandItem>
                <CommandItem onSelect={() => run(() => setImportOpen(true))}>
                  <Plus />
                  Add servers
                  <CommandShortcut>Ctrl V</CommandShortcut>
                </CommandItem>
                <CommandItem onSelect={() => run(() => store.generateMany(5000))}>
                  <Server />
                  Load 5,000 test servers (performance check)
                </CommandItem>
                <CommandItem onSelect={() => run(() => { store.clear(); setConn('off') })}>
                  <RotateCcw />
                  Preview first run (empty list)
                </CommandItem>
                <CommandItem onSelect={() => run(() => setEditing(true))}>
                  <PencilRuler />
                  Customise Home
                </CommandItem>
                <CommandItem onSelect={() => run(() => setTheme(mode === 'dark' ? 'light' : 'dark'))}>
                  {mode === 'dark' ? <Sun /> : <Moon />}
                  Switch to {mode === 'dark' ? 'light' : 'dark'} theme
                </CommandItem>
              </CommandGroup>
              <CommandSeparator />
              <CommandGroup heading="Servers">
                {servers.map((s) => (
                  <CommandItem key={s.id} value={`${s.name} ${s.city} ${s.country} ${s.protocol} ${s.transport}`} onSelect={() => run(() => connect(s.id))}>
                    <Server />
                    <span>{s.city}</span>
                    <span className="text-muted-foreground">{s.name}</span>
                    <CommandShortcut className="font-mono">{s.real == null ? s.result : `${s.real} ms`}</CommandShortcut>
                  </CommandItem>
                ))}
              </CommandGroup>
            </CommandList>
          </Command>
        </CommandDialog>
        <Toaster theme={mode} position="bottom-right" richColors closeButton offset={44} />
        <ImportDialog open={importOpen} onOpenChange={setImportOpen} onImport={(g) => { if (servers.length === 0) { store.importServers('all'); setSelected('de-fra-01'); setConnectedId(null) } else store.importServers(g) }} />
      </SidebarProvider>
    </TooltipProvider>
  )
}
