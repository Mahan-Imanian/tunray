import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { FluentProvider, Popover, PopoverSurface, PopoverTrigger } from '@fluentui/react-components'
import {
  ArrowRoutingRegular,
  Color16Regular,
  DocumentBulletList16Regular,
  Home16Filled,
  PlugConnected16Regular,
  Server16Regular,
  Settings16Regular,
  WeatherMoon16Regular,
  WeatherSunny16Regular,
} from '@fluentui/react-icons'
import { CommandPalette } from '@/components/CommandPalette'
import { Dashboard } from '@/components/Dashboard'
import type { ConnState } from '@/components/cards'
import { SERVERS } from '@/data'
import { ACCENTS, applyTheme, makeFluentTheme, type Accent, type Mode } from '@/theme'
import { cn } from '@/lib/utils'

function read(key: string, fallback: string) {
  try {
    return localStorage.getItem(key) ?? fallback
  } catch {
    return fallback
  }
}

function write(key: string, v: string) {
  try {
    localStorage.setItem(key, v)
  } catch {
    return
  }
}

function NavRow({ icon, label, active, count }: { icon: ReactNode; label: string; active?: boolean; count?: number }) {
  return (
    <button
      type="button"
      aria-current={active ? 'page' : undefined}
      className={cn(
        'flex h-[30px] w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 text-[13px] font-medium transition-colors duration-150',
        active ? 'bg-[var(--selected)] text-[var(--text-1)]' : 'text-[var(--text-2)] hover:bg-[var(--hover)] hover:text-[var(--text-1)]',
      )}
    >
      <span className={cn('grid size-4 place-items-center', active ? 'text-[var(--text-1)]' : 'text-[var(--text-3)]')}>{icon}</span>
      {label}
      {count != null && <span className="num ml-auto text-[12px] text-[var(--text-4)]">{count}</span>}
    </button>
  )
}

export default function App() {
  const [accentName, setAccentName] = useState(() => read('accent2', ACCENTS[0].name))
  const accent: Accent = ACCENTS.find((a) => a.name === accentName) ?? ACCENTS[0]
  const [mode, setMode] = useState<Mode>(() => (read('mode2', 'dark') === 'light' ? 'light' : 'dark'))
  const fluent = useMemo(() => makeFluentTheme(accent, mode), [accent, mode])
  const [conn, setConn] = useState<ConnState>('on')
  const [server, setServer] = useState('de-fra-01')
  const [editing, setEditing] = useState(false)

  useEffect(() => applyTheme(accent, mode), [accent, mode])

  const toggle = () => {
    if (conn === 'on') return setConn('off')
    if (conn === 'connecting') return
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
  const flipMode = () => {
    const m = mode === 'dark' ? 'light' : 'dark'
    setMode(m)
    write('mode2', m)
  }

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') toggle()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  const current = SERVERS.find((s) => s.id === server)!

  return (
    <FluentProvider theme={fluent} className="h-full !bg-transparent">
      <div className="flex h-full bg-[var(--surface-0)] text-[var(--text-1)]">
        <aside className="flex w-[232px] shrink-0 flex-col gap-0.5 px-3 pt-3 pb-3">
          <div className="mb-3 flex h-8 items-center gap-2.5 px-1.5">
            <span className="grid size-6 place-items-center rounded-[7px] bg-[var(--accent-a)] text-[var(--accent-ink)]">
              <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
                <path d="M4 12h6l3-7 3 14 3-7h1" />
              </svg>
            </span>
            <span className="text-[14px] font-semibold tracking-[-0.011em]">vpn-app</span>
          </div>
          <NavRow icon={<Home16Filled />} label="Home" active />
          <NavRow icon={<Server16Regular />} label="Servers" count={14} />
          <NavRow icon={<ArrowRoutingRegular />} label="Rules" />
          <NavRow icon={<PlugConnected16Regular />} label="Connections" count={38} />
          <NavRow icon={<DocumentBulletList16Regular />} label="Logs" />

          <div className="mt-5 mb-1 px-2.5 text-[12px] font-medium text-[var(--text-4)]">Subscriptions</div>
          <NavRow icon={<span className="size-2 rounded-full bg-[var(--accent-a)]" />} label="Main subscription" count={6} />
          <NavRow icon={<span className="size-2 rounded-full bg-[var(--text-4)]" />} label="Backup provider" count={4} />
          <NavRow icon={<span className="size-2 rounded-full bg-[var(--text-4)]" />} label="Added by hand" count={2} />

          <div className="mt-auto flex flex-col gap-0.5">
            <div className="mb-2 flex items-center gap-2.5 rounded-lg px-2.5 py-2 shadow-[inset_0_0_0_1px_var(--border-1)]">
              <span className={cn('size-2 rounded-full', conn === 'on' ? 'bg-[var(--accent-a)]' : conn === 'connecting' ? 'bg-[var(--warn)]' : 'bg-[var(--text-4)]')} />
              <span className="flex min-w-0 flex-col">
                <span className="truncate text-[12.5px] font-medium">{conn === 'on' ? current.name : conn === 'connecting' ? 'Connecting…' : 'Disconnected'}</span>
                <span className="num truncate text-[11.5px] text-[var(--text-4)]">{conn === 'on' ? `${current.delay} ms · All apps` : 'Ctrl + Enter to connect'}</span>
              </span>
            </div>
            <Popover positioning="above-start" withArrow={false}>
              <PopoverTrigger disableButtonEnhancement>
                <button type="button" className="flex h-[30px] w-full cursor-pointer items-center gap-2.5 rounded-md px-2.5 text-[13px] font-medium text-[var(--text-2)] hover:bg-[var(--hover)] hover:text-[var(--text-1)]">
                  <Color16Regular className="text-[var(--text-3)]" /> Appearance
                </button>
              </PopoverTrigger>
              <PopoverSurface className="!rounded-xl !border !border-[var(--border-2)] !bg-[var(--surface-pop)] !p-3 !shadow-[var(--shadow-pop)]">
                <div className="flex w-56 flex-col gap-3">
                  <span className="text-[12px] font-medium text-[var(--text-3)]">Accent</span>
                  <div className="flex gap-2">
                    {ACCENTS.map((a) => (
                      <button
                        key={a.name}
                        type="button"
                        title={a.name}
                        aria-label={a.name}
                        aria-pressed={a.name === accent.name}
                        onClick={() => {
                          setAccentName(a.name)
                          write('accent2', a.name)
                        }}
                        className="size-6 cursor-pointer rounded-full ring-offset-2 ring-offset-[var(--surface-pop)] aria-pressed:ring-2 aria-pressed:ring-[var(--text-1)]"
                        style={{ background: mode === 'dark' ? a.dark : a.light }}
                      />
                    ))}
                  </div>
                  <span className="text-[12px] font-medium text-[var(--text-3)]">Theme</span>
                  <div className="grid grid-cols-2 gap-1.5">
                    {(['dark', 'light'] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        aria-pressed={mode === m}
                        onClick={() => {
                          setMode(m)
                          write('mode2', m)
                        }}
                        className="flex h-8 cursor-pointer items-center justify-center gap-1.5 rounded-lg text-[12.5px] font-medium text-[var(--text-2)] shadow-[inset_0_0_0_1px_var(--border-1)] aria-pressed:bg-[var(--selected)] aria-pressed:text-[var(--text-1)]"
                      >
                        {m === 'dark' ? <WeatherMoon16Regular /> : <WeatherSunny16Regular />}
                        {m === 'dark' ? 'Dark' : 'Light'}
                      </button>
                    ))}
                  </div>
                </div>
              </PopoverSurface>
            </Popover>
            <NavRow icon={<Settings16Regular />} label="Settings" />
          </div>
        </aside>

        <main className="m-2 ml-0 flex min-w-0 flex-1 flex-col overflow-hidden rounded-xl border border-[var(--border-1)] bg-[color-mix(in_oklab,var(--surface-1)_55%,var(--surface-0))]">
          <div className="flex h-12 shrink-0 items-center justify-center border-b border-[var(--border-1)] px-4">
            <CommandPalette connected={conn === 'on'} onToggle={toggle} onSelect={select} onEdit={() => setEditing(true)} onTheme={flipMode} />
          </div>
          <div className="min-h-0 flex-1">
            <Dashboard conn={conn} server={server} onToggle={toggle} onSelect={select} editing={editing} setEditing={setEditing} />
          </div>
        </main>
      </div>
    </FluentProvider>
  )
}
