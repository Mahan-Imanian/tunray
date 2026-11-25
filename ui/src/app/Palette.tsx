import { Command } from 'cmdk'
import { Activity, Gauge, LayoutDashboard, Monitor, Play, Plug, Plus, Power, Route, ScrollText, Server, Settings2, Zap } from 'lucide-react'
import { Dialog, DialogContent, DialogTitle } from '@/components/ui/dialog'
import type { Page } from './pages/common'
import type { Row } from './rows'
import { ms, t } from './i18n'

type Props = {
  open: boolean
  onOpenChange: (v: boolean) => void
  servers: Row[]
  liveId: string | null
  phase: 'off' | 'connecting' | 'on'
  systemProxy: boolean
  fastest: Row | undefined
  go: (p: Page) => void
  connect: (id: string) => void
  disconnect: () => void
  testAll: () => void
  addServers: () => void
  setMode: (system: boolean) => void
}

const pages = (): [Page, string, typeof Server, string][] => [
  ['overview', t('Overview'), LayoutDashboard, 'Ctrl 1'],
  ['servers', t('Servers'), Server, 'Ctrl 2'],
  ['rules', t('Rules'), Route, 'Ctrl 3'],
  ['activity', t('Activity'), Activity, 'Ctrl 4'],
  ['logs', t('Logs'), ScrollText, 'Ctrl 5'],
  ['settings', t('Settings'), Settings2, 'Ctrl 6'],
]

/** Ctrl K: everything the app can do, by typing. */
export function Palette(p: Props) {
  const run = (f: () => void) => () => {
    p.onOpenChange(false)
    f()
  }
  const working = p.servers.filter((s) => s.result === 'ok' || s.result === 'slow')
  return (
    <Dialog open={p.open} onOpenChange={p.onOpenChange}>
      <DialogContent className="hy-dlg hy-cmd dark sm:max-w-[560px]" showCloseButton={false}>
        <DialogTitle className="sr-only">{t('Command palette')}</DialogTitle>
        <Command label={t('Command palette')} loop>
          <Command.Input autoFocus placeholder={t('Type a command or a server name')} />
          <Command.List>
            <Command.Empty>{t('Nothing matches.')}</Command.Empty>
            <Command.Group heading={t('Connection')}>
              {p.phase === 'on' ? (
                <Command.Item value="disconnect stop" onSelect={run(p.disconnect)}>
                  <Power size={15} />
                  {t('Disconnect')}
                </Command.Item>
              ) : (
                p.fastest && (
                  <Command.Item value={`connect fastest ${p.fastest.name}`} onSelect={run(() => p.connect(p.fastest!.id))}>
                    <Zap size={15} />
                    {t('Connect to the fastest')}
                    <span className="cmd-meta">
                      {p.fastest.name} · {ms(p.fastest.delay ?? '–')}
                    </span>
                  </Command.Item>
                )
              )}
              <Command.Item value="mode app ports" onSelect={run(() => p.setMode(false))} data-current={!p.systemProxy || undefined}>
                <Plug size={15} />
                {t('Use App ports')}
                {!p.systemProxy && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
              <Command.Item value="mode whole pc system proxy" onSelect={run(() => p.setMode(true))}>
                <Monitor size={15} />
                {t('Use Whole PC')}
                {p.systemProxy && <span className="cmd-meta">{t('Current')}</span>}
              </Command.Item>
            </Command.Group>
            <Command.Group heading={t('Servers')}>
              <Command.Item value="test all servers" onSelect={run(p.testAll)}>
                <Play size={15} />
                {t('Test all servers')}
              </Command.Item>
              <Command.Item value="add servers paste subscription import" onSelect={run(p.addServers)}>
                <Plus size={15} />
                {t('Add servers')}
                <kbd className="cmd-key">Ctrl V</kbd>
              </Command.Item>
              {working.map((s) => (
                <Command.Item key={s.id} value={`connect ${s.name} ${s.group} ${s.protocol} ${s.transport}`} onSelect={run(() => p.connect(s.id))} disabled={p.liveId === s.id}>
                  <Gauge size={15} />
                  {p.liveId === s.id ? t('Connected to {name}', { name: s.name }) : t('Connect to {name}', { name: s.name })}
                  <span className="cmd-meta">
                    {s.protocol} · {ms(s.delay ?? '–')}
                  </span>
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
