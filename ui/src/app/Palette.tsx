// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useDeferredValue, useEffect, useMemo, useRef, useState } from 'react'
import { Command, defaultFilter } from 'cmdk'
import { Activity, CircleGauge, Globe, Moon, ShieldCheck, Sun, SunMoon, RefreshCw, LayoutDashboard, Monitor, Play, Plug, Plus, Power, Route, ScrollText, Server, Search, Settings2, Trash2, Zap } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import { Signal } from './controls'
import { countryOf } from './country'
import { FlagIcon } from './Flag'
import type { Page } from './pages/common'
import { matchesSearch, RES, type Row } from './rows'
import type { Mode } from './types'
import { ms, t } from './i18n'
import { setThemePref, useDark, useThemePref, type ThemePref } from './theme'

type Props = {
  servers: Row[]
  liveId: string | null
  phase: 'off' | 'connecting' | 'on'
  mode: Mode
  fastest: Row | undefined
  go: (p: Page) => void
  connect: (id: string, opts?: { auto?: boolean }) => void
  disconnect: () => void
  testAll: () => void
  /** Download speed of the selected servers, how many that is, and of the live connection when there is one. */
  speedSelected: () => void
  speedCount: number
  speedCurrent?: () => void
  /** Download speed of every working server in view, and how many that is. */
  speedWorking: () => void
  workingCount: number
  newIp?: () => void
  busy: boolean
  failedCount: number
  removeFailed: () => void
  addServers: () => void
  subCount: number
  updateSubs: () => void
  setMode: (m: Mode) => void
}

const pages = (): [Page, string, typeof Server, string][] => [
  ['overview', t('Overview'), LayoutDashboard, 'Ctrl 1'],
  ['servers', t('Servers'), Server, 'Ctrl 2'],
  ['rules', t('Rules'), Route, 'Ctrl 3'],
  ['activity', t('Activity'), Activity, 'Ctrl 4'],
  ['logs', t('Logs'), ScrollText, 'Ctrl 5'],
  ['settings', t('Settings'), Settings2, 'Ctrl 6'],
]

const themes = (): [ThemePref, string, typeof Server, string][] => [
  ['system', t('Use the system theme'), SunMoon, 'system windows follow'],
  ['light', t('Use the light theme'), Sun, 'light'],
  ['dark', t('Use the dark theme'), Moon, 'dark'],
]

/** Servers shown before anything is typed, and at most while searching. */
const FASTEST = 8
const MATCHES = 20

// The servers are already matched and in order, so they keep their place (their last keyword), below a command that fits.
const rank: typeof defaultFilter = (value, search, keywords) => (value.startsWith('server ') ? 0.1 - Number(keywords?.at(-1)) / 1000 : defaultFilter(value, search, keywords))

let toggle = () => {}

export const togglePalette = () => toggle()

/** Whether it's open is known only here, so opening it doesn't draw the whole window again. */
export function Palette(p: Props) {
  const dark = useDark()
  const [open, setOpen] = useState(false)
  useEffect(() => {
    toggle = () => setOpen((v) => !v)
    return () => {
      toggle = () => {}
    }
  }, [])
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogContent className={`hy-dlg hy-cmd${dark} sm:max-w-[600px]`} showCloseButton={false}>
        <DialogTitle className="sr-only">{t('Command palette')}</DialogTitle>
        <Commands {...p} close={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  )
}

/** Exists only while the palette is open. */
function Commands(p: Props & { close: () => void }) {
  const themePref = useThemePref()
  const [q, setQ] = useState('')
  const run = (f: () => void) => () => {
    p.close()
    f()
  }
  const working = useMemo(() => p.servers.filter((s) => s.result === 'ok' || s.result === 'slow').sort((a, b) => (a.delay ?? 1e9) - (b.delay ?? 1e9)), [p.servers])
  // Working ones first. The others are found by name, since a first look at the list can come before any test.
  const all = useMemo(() => [...working, ...p.servers.filter((s) => s.result !== 'ok' && s.result !== 'slow' && s.result !== 'unsupported')], [working, p.servers])
  const typed = useDeferredValue(q)
  const words = typed.trim().toLowerCase().split(/\s+/).filter(Boolean)
  const found = words.length
    ? all.filter((s) => {
        const text = `connect ${t('Connect to {name}', { name: s.name })}`.toLowerCase()
        return words.every((w) => text.includes(w) || matchesSearch(s, w))
      })
    : working
  const shown = found.slice(0, words.length ? MATCHES : FASTEST)
  const list = useRef<HTMLDivElement>(null)
  useEffect(() => {
    list.current?.scrollTo({ top: 0 })
  }, [typed])
  return (
        <Command label={t('Command palette')} loop filter={rank}>
          <label className="cmd-find">
            <Search size={18} aria-hidden />
            <Command.Input autoFocus value={q} onValueChange={setQ} placeholder={t('Type a command or a server name')} />
          </label>
          <Command.List ref={list}>
            <Command.Empty>{t('Nothing matches.')}</Command.Empty>
            <Command.Group heading={t('Connection')}>
              {p.phase !== 'on' &&
                p.fastest && (
                  <Command.Item value={`connect fastest ${p.fastest.name}`} keywords={[t('Connect to the fastest')]} onSelect={run(() => p.connect(p.fastest!.id, { auto: true }))}>
                    <span className="cmd-ic"><Zap size={16} /></span>
                    {t('Connect to the fastest')}
                    <span className="cmd-meta">
                      {p.fastest.name} · {ms(p.fastest.delay ?? '–')}
                    </span>
                  </Command.Item>
                )}
              {p.speedCurrent && (
                <Command.Item value="test this connection speed download bandwidth" keywords={[t("Test this connection's speed")]} onSelect={run(p.speedCurrent)}>
                  <span className="cmd-ic"><CircleGauge size={16} /></span>
                  {t("Test this connection's speed")}
                </Command.Item>
              )}
              {p.newIp && (
                <Command.Item value="new ip address warp rotate change" keywords={[t('New IP')]} onSelect={run(p.newIp)}>
                  <span className="cmd-ic"><RefreshCw size={16} /></span>
                  {t('New IP')}
                  <span className="cmd-meta">WARP</span>
                </Command.Item>
              )}
              <Command.Item value="mode app ports" keywords={[t('Use App ports')]} onSelect={run(() => p.setMode('ports'))}>
                <span className="cmd-ic"><Plug size={16} /></span>
                {t('Use App ports')}
                {p.mode === 'ports' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              <Command.Item value="mode whole pc system proxy" keywords={[t('Use Whole PC')]} onSelect={run(() => p.setMode('system'))}>
                <span className="cmd-ic"><Monitor size={16} /></span>
                {t('Use Whole PC')}
                {p.mode === 'system' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              <Command.Item value="mode vpn tun adapter every app" keywords={[t('Use VPN mode')]} onSelect={run(() => p.setMode('vpn'))}>
                <span className="cmd-ic"><ShieldCheck size={16} /></span>
                {t('Use VPN mode')}
                {p.mode === 'vpn' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              {/* Last, so Ctrl K and Enter never drops the connection by accident. */}
              {p.phase === 'on' && (
                <Command.Item value="disconnect stop" keywords={[t('Disconnect')]} onSelect={run(p.disconnect)}>
                  <span className="cmd-ic"><Power size={16} /></span>
                  {t('Disconnect')}
                </Command.Item>
              )}
            </Command.Group>
            <Command.Group heading={t('Servers')}>
              <Command.Item value="test all servers" keywords={[t('Test all servers')]} onSelect={run(p.testAll)}>
                <span className="cmd-ic"><Play size={16} /></span>
                {t('Test all servers')}
              </Command.Item>
              {p.speedCount > 0 && !p.busy && (
                <Command.Item value="test download speed of selected servers bandwidth" keywords={[t('Test download speed of selected servers')]} onSelect={run(p.speedSelected)}>
                  <span className="cmd-ic"><CircleGauge size={16} /></span>
                  {t('Test download speed of selected servers')}
                  {p.speedCount > 1 && <span className="cmd-meta">{t('{n} servers', { n: p.speedCount })}</span>}
                </Command.Item>
              )}
              {p.workingCount > 0 && !p.busy && (
                <Command.Item value="test download speed of working servers bandwidth" keywords={[t('Test download speed of working servers')]} onSelect={run(p.speedWorking)}>
                  <span className="cmd-ic"><CircleGauge size={16} /></span>
                  {t('Test download speed of working servers')}
                  {p.workingCount > 1 && <span className="cmd-meta">{t('{n} servers', { n: p.workingCount })}</span>}
                </Command.Item>
              )}
              {p.failedCount > 0 && (
                <Command.Item value="remove failed servers delete clean" keywords={[t('Remove {n} failed', { n: p.failedCount })]} onSelect={run(p.removeFailed)}>
                  <span className="cmd-ic"><Trash2 size={16} /></span>
                  {t('Remove {n} failed', { n: p.failedCount })}
                </Command.Item>
              )}
              <Command.Item value="add servers paste subscription import" keywords={[t('Add servers')]} onSelect={run(p.addServers)}>
                <span className="cmd-ic"><Plus size={16} /></span>
                {t('Add servers')}
                <kbd className="cmd-key">Ctrl V</kbd>
              </Command.Item>
              {p.subCount > 0 && (
                <Command.Item value="update subscriptions refresh" keywords={[t('Update subscriptions')]} onSelect={run(p.updateSubs)}>
                  <span className="cmd-ic"><RefreshCw size={16} /></span>
                  {t('Update subscriptions')}
                  <kbd className="cmd-key">Ctrl U</kbd>
                </Command.Item>
              )}
              {shown.map((s, i) => {
                const country = s.country ?? countryOf(s.name)
                return (
                <Command.Item
                  key={s.id}
                  className="cmd-server"
                  value={`server ${s.id}`}
                  keywords={[String(i)]}
                  aria-label={p.liveId === s.id ? t('Connected to {name}', { name: s.name }) : t('Connect to {name}', { name: s.name })}
                  onSelect={run(() => p.connect(s.id))}
                  disabled={p.liveId === s.id}
                >
                  {country ? <FlagIcon country={country} /> : <span className="cmd-ic"><Globe size={16} /></span>}
                  <span className="cmd-name">
                    <b><bdi>{s.name}</bdi></b>
                    <small>{s.protocol}</small>
                  </span>
                  <span className={`cmd-delay ${s.result}`}>
                    {p.liveId === s.id ? t('Connected') : s.result === 'ok' || s.result === 'slow' ? ms(s.delay ?? '–') : RES[s.result].t}
                    <Signal delay={s.delay} result={s.result} />
                  </span>
                </Command.Item>
                )
              })}
            </Command.Group>
            <Command.Group heading={t('Appearance')}>
              {themes().map(([id, label, Icon, words]) => (
                <Command.Item key={id} value={`theme appearance ${words}`} keywords={[label]} onSelect={run(() => setThemePref(id))}>
                  <span className="cmd-ic"><Icon size={16} /></span>
                  {label}
                  {themePref === id && <span className="cmd-meta">{t('Current')}</span>}
                </Command.Item>
              ))}
            </Command.Group>
            <Command.Group heading={t('Go to')}>
              {pages().map(([id, label, Icon, key]) => (
                <Command.Item key={id} value={`go ${label}`} onSelect={run(() => p.go(id))}>
                  <span className="cmd-ic"><Icon size={16} /></span>
                  {label}
                  <kbd className="cmd-key">{key}</kbd>
                </Command.Item>
              ))}
            </Command.Group>
          </Command.List>
          {words.length > 0 && found.length > shown.length && <p className="cmd-more">{t('{n} more match. Type more of the name to narrow it down.', { n: found.length - shown.length })}</p>}
        </Command>
  )
}
