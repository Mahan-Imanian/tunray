import { useEffect, useState } from 'react'
import { Activity, ChevronsUpDown, House, Link2, ListTree, Moon, Palette, Plus, Route, RotateCcw, Search, Server, Settings, Sun, Waypoints, Check, PencilRuler, Power } from 'lucide-react'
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
import type { ConnState } from '@/components/home'
import { SERVERS } from '@/data'
import { ACCENTS, applyAppearance, readPref, writePref, type Mode } from '@/lib/appearance'
import { cn } from '@/lib/utils'

const NAV = [
  { label: 'Home', icon: House, active: true },
  { label: 'Servers', icon: Server, badge: '14' },
  { label: 'Rules', icon: Route },
  { label: 'Connections', icon: Waypoints, badge: '38' },
  { label: 'Logs', icon: ListTree },
]

const SUBS = [
  { label: 'Main subscription', count: 6 },
  { label: 'Backup provider', count: 4 },
  { label: 'Added by hand', count: 2 },
]

export default function App() {
  const [accentName, setAccentName] = useState(() => readPref('accent3', 'Emerald'))
  const accent = ACCENTS.find((a) => a.name === accentName) ?? ACCENTS[0]
  const [mode, setMode] = useState<Mode>(() => (readPref('mode3', 'dark') === 'light' ? 'light' : 'dark'))
  const [conn, setConn] = useState<ConnState>('on')
  const [server, setServer] = useState('de-fra-01')
  const [editing, setEditing] = useState(false)
  const [palette, setPalette] = useState(false)
  const [reset, setReset] = useState(0)

  useEffect(() => applyAppearance(accent, mode), [accent, mode])

  const toggle = () => {
    if (conn === 'connecting') return
    if (conn === 'on') return setConn('off')
    setConn('connecting')
    setTimeout(() => setConn('on'), 1600)
  }
  const select = (id: string) => {
    setServer(id)
    if (conn === 'on') {
      setConn('connecting')
      setTimeout(() => setConn('on'), 1100)
    }
  }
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
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') toggle()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  const current = SERVERS.find((s) => s.id === server)!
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
                    <span className="truncate text-sm font-semibold">vpn-app</span>
                    <span className="truncate text-xs text-muted-foreground">Xray-core 26.11.9</span>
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
                      <SidebarMenuButton isActive={n.active} tooltip={n.label}>
                        <n.icon />
                        <span>{n.label}</span>
                      </SidebarMenuButton>
                      {n.badge && <SidebarMenuBadge>{n.badge}</SidebarMenuBadge>}
                    </SidebarMenuItem>
                  ))}
                </SidebarMenu>
              </SidebarGroupContent>
            </SidebarGroup>
            <SidebarGroup>
              <SidebarGroupLabel>Subscriptions</SidebarGroupLabel>
              <SidebarGroupAction title="Add subscription">
                <Plus />
              </SidebarGroupAction>
              <SidebarGroupContent>
                <SidebarMenu>
                  {SUBS.map((s) => (
                    <SidebarMenuItem key={s.label}>
                      <SidebarMenuButton tooltip={s.label}>
                        <Link2 />
                        <span>{s.label}</span>
                      </SidebarMenuButton>
                      <SidebarMenuBadge>{s.count}</SidebarMenuBadge>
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
                <DropdownMenu>
                  <DropdownMenuTrigger render={<SidebarMenuButton size="lg" className="data-popup-open:bg-sidebar-accent" />}>
                    <span className="relative flex aspect-square size-8 items-center justify-center rounded-lg border bg-background">
                      <Power className="size-4" />
                      <span className={cn('absolute -right-0.5 -bottom-0.5 size-2.5 rounded-full border-2 border-sidebar', conn === 'on' ? 'bg-[var(--protected)]' : conn === 'connecting' ? 'bg-[var(--warn)]' : 'bg-muted-foreground')} />
                    </span>
                    <span className="grid flex-1 text-left leading-tight">
                      <span className="truncate text-sm font-medium">{conn === 'on' ? current.city : conn === 'connecting' ? 'Connecting' : 'Disconnected'}</span>
                      <span className="truncate text-xs text-muted-foreground">{conn === 'on' ? `${current.name}, ${current.delay} ms` : 'Ctrl + Enter to connect'}</span>
                    </span>
                    <ChevronsUpDown className="ml-auto size-4" />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent side="top" align="start" className="w-60">
                    <DropdownMenuGroup>
                      <DropdownMenuLabel>Quick connect</DropdownMenuLabel>
                      {SERVERS.slice(0, 4).map((s) => (
                        <DropdownMenuItem key={s.id} onClick={() => select(s.id)}>
                          {s.city}
                          <span className="ml-auto font-mono text-xs text-muted-foreground">{s.delay ?? '–'} ms</span>
                          {s.id === server && <Check className="size-3.5" />}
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
          <header className="flex h-14 shrink-0 items-center gap-2 border-b px-4 lg:px-6">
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
          </header>
          <div className="min-h-0 flex-1 overflow-x-hidden overflow-y-auto py-4" style={{ scrollbarGutter: 'stable' }}>
            <Dashboard conn={conn} server={server} onToggle={toggle} onSelect={select} editing={editing} setEditing={setEditing} resetSignal={reset} dark={mode === 'dark'} accent={accent.rgb} />
          </div>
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
                {SERVERS.map((s) => (
                  <CommandItem key={s.id} value={`${s.name} ${s.city} ${s.country} ${s.protocol} ${s.transport}`} onSelect={() => run(() => select(s.id))}>
                    <Server />
                    <span>{s.city}</span>
                    <span className="text-muted-foreground">{s.name}</span>
                    <CommandShortcut className="font-mono">{s.delay == null ? 'timeout' : `${s.delay} ms`}</CommandShortcut>
                  </CommandItem>
                ))}
              </CommandGroup>
            </CommandList>
          </Command>
        </CommandDialog>
      </SidebarProvider>
    </TooltipProvider>
  )
}
