// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { Command } from 'cmdk'
import { Activity, CircleGauge, Moon, ShieldCheck, Sun, SunMoon, RefreshCw, Gauge, LayoutDashboard, Monitor, Play, Plug, Plus, Power, Route, ScrollText, Server, Settings2, Trash2, Zap } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import type { Page } from './pages/common'
import type { Row } from './rows'
import type { Mode } from './types'
import { ms, t } from './i18n'
import { keys } from './system'
import { setThemePref, useDark, useThemePref, type ThemePref } from './theme'

type Props = {
  open: boolean
  onOpenChange: (v: boolean) => void
  servers: Row[]
  liveId: string | null
  phase: 'off' | 'connecting' | 'on'
  mode: Mode
  fastest: Row | undefined
  go: (p: Page) => void
  connect: (id: string) => void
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
  ['overview', t('Overview'), LayoutDashboard, keys('Ctrl 1')],
  ['servers', t('Servers'), Server, keys('Ctrl 2')],
  ['rules', t('Rules'), Route, keys('Ctrl 3')],
  ['activity', t('Activity'), Activity, keys('Ctrl 4')],
  ['logs', t('Logs'), ScrollText, keys('Ctrl 5')],
  ['settings', t('Settings'), Settings2, keys('Ctrl 6')],
]

const themes = (): [ThemePref, string, typeof Server, string][] => [
  ['system', t('Use the system theme'), SunMoon, 'system windows follow'],
  ['light', t('Use the light theme'), Sun, 'light'],
  ['dark', t('Use the dark theme'), Moon, 'dark'],
]

export function Palette(p: Props) {
  const dark = useDark()
  const themePref = useThemePref()
  const run = (f: () => void) => () => {
    p.onOpenChange(false)
    f()
  }
  const working = p.servers.filter((s) => s.result === 'ok' || s.result === 'slow')
  return (
    <Dialog open={p.open} onOpenChange={p.onOpenChange}>
      <DialogContent className={`hy-dlg hy-cmd${dark} sm:max-w-[560px]`} showCloseButton={false}>
        <DialogTitle className="sr-only">{t('Command palette')}</DialogTitle>
        <Command label={t('Command palette')} loop>
          <Command.Input autoFocus placeholder={t('Type a command or a server name')} />
          <Command.List>
            <Command.Empty>{t('Nothing matches.')}</Command.Empty>
            <Command.Group heading={t('Connection')}>
              {p.phase !== 'on' &&
                p.fastest && (
                  <Command.Item value={`connect fastest ${p.fastest.name}`} keywords={[t('Connect to the fastest')]} onSelect={run(() => p.connect(p.fastest!.id))}>
                    <Zap size={15} />
                    {t('Connect to the fastest')}
                    <span className="cmd-meta">
                      {p.fastest.name} · {ms(p.fastest.delay ?? '–')}
                    </span>
                  </Command.Item>
                )}
              {p.speedCurrent && (
                <Command.Item value="test this connection speed download bandwidth" keywords={[t("Test this connection's speed")]} onSelect={run(p.speedCurrent)}>
                  <CircleGauge size={15} />
                  {t("Test this connection's speed")}
                </Command.Item>
              )}
              {p.newIp && (
                <Command.Item value="new ip address warp rotate change" keywords={[t('New IP')]} onSelect={run(p.newIp)}>
                  <RefreshCw size={15} />
                  {t('New IP')}
                  <span className="cmd-meta">WARP</span>
                </Command.Item>
              )}
              <Command.Item value="mode app ports" keywords={[t('Use App ports')]} onSelect={run(() => p.setMode('ports'))}>
                <Plug size={15} />
                {t('Use App ports')}
                {p.mode === 'ports' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              <Command.Item value="mode whole pc system proxy" keywords={[t('Use Whole PC')]} onSelect={run(() => p.setMode('system'))}>
                <Monitor size={15} />
                {t('Use Whole PC')}
                {p.mode === 'system' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              <Command.Item value="mode vpn tun adapter every app" keywords={[t('Use VPN mode')]} onSelect={run(() => p.setMode('vpn'))}>
                <ShieldCheck size={15} />
                {t('Use VPN mode')}
                {p.mode === 'vpn' && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              {/* Last, so Ctrl K and Enter never drops the connection by accident. */}
              {p.phase === 'on' && (
                <Command.Item value="disconnect stop" keywords={[t('Disconnect')]} onSelect={run(p.disconnect)}>
                  <Power size={15} />
                  {t('Disconnect')}
                </Command.Item>
              )}
            </Command.Group>
            <Command.Group heading={t('Servers')}>
              <Command.Item value="test all servers" keywords={[t('Test all servers')]} onSelect={run(p.testAll)}>
                <Play size={15} />
                {t('Test all servers')}
              </Command.Item>
              {p.speedCount > 0 && !p.busy && (
                <Command.Item value="test download speed of selected servers bandwidth" keywords={[t('Test download speed of selected servers')]} onSelect={run(p.speedSelected)}>
                  <CircleGauge size={15} />
                  {t('Test download speed of selected servers')}
                  {p.speedCount > 1 && <span className="cmd-meta">{t('{n} servers', { n: p.speedCount })}</span>}
                </Command.Item>
              )}
              {p.workingCount > 0 && !p.busy && (
                <Command.Item value="test download speed of working servers bandwidth" keywords={[t('Test download speed of working servers')]} onSelect={run(p.speedWorking)}>
                  <CircleGauge size={15} />
                  {t('Test download speed of working servers')}
                  {p.workingCount > 1 && <span className="cmd-meta">{t('{n} servers', { n: p.workingCount })}</span>}
                </Command.Item>
              )}
              {p.failedCount > 0 && (
                <Command.Item value="remove failed servers delete clean" keywords={[t('Remove {n} failed', { n: p.failedCount })]} onSelect={run(p.removeFailed)}>
                  <Trash2 size={15} />
                  {t('Remove {n} failed', { n: p.failedCount })}
                </Command.Item>
              )}
              <Command.Item value="add servers paste subscription import" keywords={[t('Add servers')]} onSelect={run(p.addServers)}>
                <Plus size={15} />
                {t('Add servers')}
                <kbd className="cmd-key">{keys('Ctrl V')}</kbd>
              </Command.Item>
              {p.subCount > 0 && (
                <Command.Item value="update subscriptions refresh" keywords={[t('Update subscriptions')]} onSelect={run(p.updateSubs)}>
                  <RefreshCw size={15} />
                  {t('Update subscriptions')}
                  <kbd className="cmd-key">{keys('Ctrl U')}</kbd>
                </Command.Item>
              )}
              {working.map((s) => (
                <Command.Item key={s.id} value={`connect ${s.name} ${s.group} ${s.protocol} ${s.transport}`} keywords={[t('Connect to {name}', { name: s.name })]} onSelect={run(() => p.connect(s.id))} disabled={p.liveId === s.id}>
                  <Gauge size={15} />
                  {p.liveId === s.id ? t('Connected to {name}', { name: s.name }) : t('Connect to {name}', { name: s.name })}
                  <span className="cmd-meta">
                    {s.protocol} · {ms(s.delay ?? '–')}
                  </span>
                </Command.Item>
              ))}
            </Command.Group>
            <Command.Group heading={t('Appearance')}>
              {themes().map(([id, label, Icon, words]) => (
                <Command.Item key={id} value={`theme appearance ${words}`} keywords={[label]} onSelect={run(() => setThemePref(id))}>
                  <Icon size={15} />
                  {label}
                  {themePref === id && <span className="cmd-meta">{t('Current')}</span>}
                </Command.Item>
              ))}
            </Command.Group>
            <Command.Group heading={t('Go to')}>
              {pages().map(([id, label, Icon, key]) => (
                <Command.Item key={id} value={`go ${label}`} onSelect={run(() => p.go(id))}>
                  <Icon size={15} />
                  {label}
                  <kbd className="cmd-key">{key}</kbd>
                </Command.Item>
              ))}
            </Command.Group>
          </Command.List>
        </Command>
      </DialogContent>
    </Dialog>
  )
}
