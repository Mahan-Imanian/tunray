import { useEffect, useMemo, useState } from 'react'
import {
  Button,
  FluentProvider,
  NavDrawer,
  NavDrawerBody,
  NavDrawerFooter,
  NavItem,
  Popover,
  PopoverSurface,
  PopoverTrigger,
  ToggleButton,
  Tooltip,
} from '@fluentui/react-components'
import {
  ArrowRouting20Filled,
  ArrowRouting20Regular,
  Color20Regular,
  DocumentBulletList20Filled,
  DocumentBulletList20Regular,
  Home20Filled,
  Home20Regular,
  PlugConnected20Filled,
  PlugConnected20Regular,
  Server20Filled,
  Server20Regular,
  Settings20Filled,
  Settings20Regular,
  bundleIcon,
} from '@fluentui/react-icons'
import { Dashboard } from '@/components/Dashboard'
import { ACCENTS, bridgeToShadcn, makeTheme, type Mode } from '@/theme'

const HomeIcon = bundleIcon(Home20Filled, Home20Regular)
const ServerIcon = bundleIcon(Server20Filled, Server20Regular)
const RulesIcon = bundleIcon(ArrowRouting20Filled, ArrowRouting20Regular)
const ConnIcon = bundleIcon(PlugConnected20Filled, PlugConnected20Regular)
const LogIcon = bundleIcon(DocumentBulletList20Filled, DocumentBulletList20Regular)
const SettingsIcon = bundleIcon(Settings20Filled, Settings20Regular)

function read<T extends string>(key: string, fallback: T): T {
  try {
    return (localStorage.getItem(key) as T) || fallback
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

function systemMode(): Mode {
  return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

export default function App() {
  const [accent, setAccent] = useState<string>(() => read<string>('accent', ACCENTS[0].hex))
  const [pref, setPref] = useState<'system' | Mode>(() => read('theme', 'system'))
  const [sys, setSys] = useState<Mode>(systemMode)
  const mode: Mode = pref === 'system' ? sys : pref
  const theme = useMemo(() => makeTheme(accent, mode), [accent, mode])

  useEffect(() => {
    const mq = window.matchMedia('(prefers-color-scheme: dark)')
    const on = () => setSys(mq.matches ? 'dark' : 'light')
    mq.addEventListener('change', on)
    return () => mq.removeEventListener('change', on)
  }, [])

  useEffect(() => bridgeToShadcn(theme, mode), [theme, mode])

  return (
    <FluentProvider theme={theme} className="h-full !bg-transparent">
      <div className="flex h-full bg-background text-foreground">
        <NavDrawer open type="inline" selectedValue="home" className="!w-[220px] shrink-0 border-r !bg-background">
          <div className="flex h-14 items-center gap-2.5 px-4">
            <span className="grid size-7 place-items-center rounded-lg bg-primary text-[13px] font-bold text-primary-foreground">V</span>
            <span className="text-[15px] font-semibold">vpn-app</span>
          </div>
          <NavDrawerBody>
            <NavItem icon={<HomeIcon />} value="home">Home</NavItem>
            <NavItem icon={<ServerIcon />} value="servers">Servers</NavItem>
            <NavItem icon={<RulesIcon />} value="rules">Rules</NavItem>
            <NavItem icon={<ConnIcon />} value="connections">Connections</NavItem>
            <NavItem icon={<LogIcon />} value="logs">Logs</NavItem>
          </NavDrawerBody>
          <NavDrawerFooter>
            <Popover positioning="above-start">
              <PopoverTrigger disableButtonEnhancement>
                <Button appearance="subtle" icon={<Color20Regular />} style={{ justifyContent: 'flex-start', width: '100%', fontWeight: 400, paddingInline: 10 }}>
                  Appearance
                </Button>
              </PopoverTrigger>
              <PopoverSurface className="w-64">
                <div className="flex flex-col gap-3">
                  <span className="text-[13px] font-semibold">Accent colour</span>
                  <div className="flex flex-wrap gap-2">
                    {ACCENTS.map((a) => (
                      <Tooltip key={a.hex} content={a.name} relationship="label">
                        <button
                          type="button"
                          onClick={() => {
                            setAccent(a.hex)
                            write('accent', a.hex)
                          }}
                          aria-pressed={accent === a.hex}
                          className="size-7 cursor-pointer rounded-full border-2 border-card ring-1 ring-border aria-pressed:ring-2 aria-pressed:ring-foreground"
                          style={{ background: a.hex }}
                        />
                      </Tooltip>
                    ))}
                  </div>
                  <span className="text-[13px] font-semibold">Theme</span>
                  <div className="flex gap-1">
                    {(['system', 'light', 'dark'] as const).map((p) => (
                      <ToggleButton
                        key={p}
                        size="small"
                        checked={pref === p}
                        appearance={pref === p ? 'primary' : 'secondary'}
                        onClick={() => {
                          setPref(p)
                          write('theme', p)
                        }}
                      >
                        {p === 'system' ? 'Windows' : p === 'light' ? 'Light' : 'Dark'}
                      </ToggleButton>
                    ))}
                  </div>
                </div>
              </PopoverSurface>
            </Popover>
            <NavItem icon={<SettingsIcon />} value="settings">Settings</NavItem>
          </NavDrawerFooter>
        </NavDrawer>
        <main className="min-w-0 flex-1">
          <Dashboard />
        </main>
      </div>
    </FluentProvider>
  )
}
