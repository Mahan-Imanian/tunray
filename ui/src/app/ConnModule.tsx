// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useLayoutEffect, useMemo, useRef } from 'react'
import { AlertTriangle, ArrowDown, ArrowUp, Check, ChevronsUpDown, Monitor, Plug, Power, ShieldAlert, ShieldCheck, X } from 'lucide-react'
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { StateGlyph } from './controls'
import { useDark } from './theme'
import { SessionClock } from './SessionClock'
import { ms, rate, size, t } from './i18n'
import { Fit } from './Fit'
import { MODE_LABEL, stageLine } from './pages/common'
import type { Row } from './rows'
import type { Conflict, Mode, StartStage } from './types'
import type { TrafficState } from './useEngine'
import type { NewIpState } from './pages/common'
import { useEdges } from './useEdges'

type Phase = 'off' | 'connecting' | 'on'

function conflictLabel(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t('{name} is on', { name: c.name })
  return t('Another app set a Windows proxy')
}

function conflictDetail(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t("Running TunRay on top of {name} can slow things down or send some traffic the wrong way. If {name}'s firewall or kill switch is on, VPN mode won't start at all. Disconnect {name} and this message goes away on its own.", { name: c.name })
  return t('Another app has set a Windows proxy. TunRay puts it back when you disconnect.')
}

/** The conflicts in full, in a popover, so they never push the pages out of the sidebar. */
function ConflictDetails({ conflicts }: { conflicts: Conflict[] }) {
  const dark = useDark()
  return (
    <PopoverContent side="inline-end" align="end" sideOffset={12} className={`hy-dlg clean-pop cw-pop${dark}`} aria-label={conflicts.map(conflictLabel).join(t(', '))}>
      {conflicts.map((c) => (
        <div key={c.kind + c.name}>
          <b className="clean-pop-t">{conflictLabel(c)}</b>
          <p>{conflictDetail(c)}</p>
        </div>
      ))}
    </PopoverContent>
  )
}

function ConflictRow({ conflicts, rail }: { conflicts: Conflict[]; rail?: boolean }) {
  if (!conflicts.length) return null
  const main = conflicts.find((c) => c.kind === 'vpn_adapter') ?? conflicts[0]
  const label = conflictLabel(main)
  return (
    <Popover>
      {rail ? (
        <PopoverTrigger render={<button type="button" className="cm-warn" aria-label={label} title={label} />}>
          <AlertTriangle size={16} aria-hidden />
        </PopoverTrigger>
      ) : (
        <div className="cw-row">
          <AlertTriangle size={14} aria-hidden />
          <span title={label}>{label}</span>
          <PopoverTrigger render={<button type="button" className="cw-more" />}>{t('Details')}</PopoverTrigger>
        </div>
      )}
      <ConflictDetails conflicts={conflicts} />
    </Popover>
  )
}

const MODE_ICON = { ports: Plug, system: Monitor, vpn: ShieldCheck }
const MODES: Mode[] = ['ports', 'system', 'vpn']
// Getters, so the names follow the language picked after this module loads.
const MODE_SHORT: Record<Mode, string> = {
  get ports() {
    return t('App ports@short')
  },
  get system() {
    return MODE_LABEL.system
  },
  get vpn() {
    return t('VPN mode@short')
  },
}

const REACH: Record<Mode, () => string> = {
  ports: () => t('Apps you set up'),
  system: () => t('Browsers and most apps'),
  vpn: () => t('Every app, games too'),
}

/** The mode in use, and a menu of all three with what each covers. The narrow sidebar has room for the name only. */
function ModeMenu({ mode, disabled, onMode, narrow }: { mode: Mode; disabled: boolean; onMode: (m: Mode) => void; narrow?: boolean }) {
  const dark = useDark()
  const Icon = MODE_ICON[mode]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<button type="button" className={narrow ? 'cm-mode' : 'cm-who'} disabled={disabled} aria-label={`${t('Who uses the connection')}: ${MODE_LABEL[mode]}`} title={narrow ? MODE_LABEL[mode] : undefined} />}>
        <Icon size={narrow ? 16 : 20} aria-hidden />
        {narrow ? (
          <span>{MODE_SHORT[mode]}</span>
        ) : (
          <>
            <span>
              <b>{MODE_LABEL[mode]}</b>
              <small>{REACH[mode]()}</small>
            </span>
            <ChevronsUpDown size={16} className="go" aria-hidden />
          </>
        )}
      </DropdownMenuTrigger>
      <DropdownMenuContent className={`hy-menu who-menu${dark}`} side={narrow ? 'inline-end' : 'top'} align={narrow ? 'end' : 'start'} sideOffset={8}>
        <DropdownMenuRadioGroup value={mode} onValueChange={(m) => m !== mode && onMode(m as Mode)}>
          {MODES.map((m) => {
            const I = MODE_ICON[m]
            return (
              <DropdownMenuRadioItem key={m} value={m} closeOnClick>
                <I size={20} aria-hidden />
                <span>
                  <b>{MODE_LABEL[m]}</b>
                  <small>{REACH[m]()}</small>
                </span>
                {m === mode && <Check size={18} aria-hidden />}
              </DropdownMenuRadioItem>
            )
          })}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** Below this a direction counts as idle, so background chatter doesn't read as use. */
const IDLE = 2_000

/** How far back the sidebar's trace goes. */
const TRACE_MS = 40_000

function Trace({ history }: { history: TrafficState['history'] }) {
  const W = 200
  const H = 34
  const { down, up, start } = useMemo(() => {
    const end = history[history.length - 1]?.at ?? 0
    const pts = history.filter((p) => end - p.at <= TRACE_MS)
    if (pts.length < 2) return { down: '', up: '', start: '0' }
    // Scaled to the busiest moment, with a floor so a trickle stays a trickle.
    const max = Math.max(50_000, ...pts.map((p) => Math.max(p.down, p.up))) * 1.15
    const x = (at: number) => W - ((end - at) / TRACE_MS) * W
    const y = (v: number) => H - 2 - (v / max) * (H - 4)
    const path = (k: 'down' | 'up') => pts.map((p, i) => `${i ? 'L' : 'M'}${x(p.at).toFixed(1)},${y(p[k]).toFixed(1)}`).join('')
    return { down: path('down'), up: path('up'), start: x(pts[0].at).toFixed(1) }
  }, [history])
  return (
    <svg className="lv-trace" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden>
      {down && <path className="dn-fill" d={`${down}L${W},${H}L${start},${H}Z`} />}
      {down && <path className="dn" d={down} />}
      {up && <path className="up" d={up} />}
      {!down && <path className="flat" d={`M0,${H - 2}L${W},${H - 2}`} />}
    </svg>
  )
}

/** Live speeds of the connection, with what it carried since connecting. */
function LiveMeter({ on, traffic }: { on: boolean; traffic: TrafficState }) {
  const now = on ? traffic.now : null
  const dn = now?.down_per_sec ?? 0
  const upr = now?.up_per_sec ?? 0
  const label = now ? t('Download {down}, upload {up}. {got} received and {sent} sent since connecting.', { down: rate(dn), up: rate(upr), got: size(now.down_total), sent: size(now.up_total) }) : on ? t('Measuring speed…') : t('Not connected')
  return (
    <div className={`lv${on ? ' on' : ''}`} role="group" aria-label={label} title={label}>
      <div className="lv-row">
        <span className={`lv-dir dn${dn >= IDLE ? ' busy' : ''}`}>
          <ArrowDown size={13} aria-hidden />
          <b>{now ? rate(dn) : '–'}</b>
        </span>
        <span className={`lv-dir up${upr >= IDLE ? ' busy' : ''}`}>
          <ArrowUp size={13} aria-hidden />
          <b>{now ? rate(upr) : '–'}</b>
        </span>
      </div>
      <Trace history={on ? traffic.history : []} />
      <div className="lv-tot">
        {now ? (
          <>
            <span title={t('{n} received', { n: size(now.down_total) })}>
              <ArrowDown size={11} aria-hidden />
              <span className="sr-only">{t('{n} received', { n: size(now.down_total) })}</span>
              <span aria-hidden>{size(now.down_total)}</span>
            </span>
            <span title={t('{n} sent', { n: size(now.up_total) })}>
              <ArrowUp size={11} aria-hidden />
              <span className="sr-only">{t('{n} sent', { n: size(now.up_total) })}</span>
              <span aria-hidden>{size(now.up_total)}</span>
            </span>
          </>
        ) : (
          <span>{t('Measuring speed…')}</span>
        )}
      </div>
    </div>
  )
}

/** Heights of the full module by what it shows. The compact one takes the same room, so the pages above stay put. */
const heights = new Map<string, number>()

// On Overview, which draws the full route itself, the sidebar keeps only a compact status row.
export function ConnModule(p: {
  phase: Phase
  switching: boolean
  server: Row | undefined
  verifiedMs: number | null | undefined
  since: number | null | undefined
  mode: Mode
  conflicts: Conflict[]
  disabled: boolean
  /** Narrow window: the sidebar is a navigation rail, so only the state and the main button fit. */
  rail?: boolean
  /** The window lost its link to the engine, so the last known state may be out of date. */
  linkLost?: boolean
  /** The engine lost its link to the VPN-mode service and is checking that VPN mode still runs. */
  serviceLost?: boolean
  /** The kill switch blocks traffic until VPN mode runs again. Disconnect lifts the block. */
  blocked?: boolean
  /** VPN mode went off and TunRay keeps trying to turn it back on. */
  retrying?: boolean
  gaveUp?: boolean
  compact?: boolean
  /** The step an OpenVPN start has reached, shown under the server while connecting. */
  stage?: StartStage | null
  /** Live speeds, shown above the mode while the full module is in sight. */
  traffic?: TrafficState
  /** While a WARP server is live: gets another IP address from it. */
  newIp?: NewIpState
  onConnect: () => void
  onDisconnect: () => void
  onMode: (m: Mode) => void
}) {
  const { phase, server } = p
  const top = useRef<HTMLDivElement>(null)
  useEdges(top, `${phase} ${p.conflicts.length} ${!!p.blocked} ${!!p.retrying} ${!!p.gaveUp} ${!!p.rail} ${!!p.compact}`)
  const box = useRef<HTMLElement>(null)
  const shape = `${phase} ${p.conflicts.length} ${!!p.blocked} ${!!p.retrying} ${!!p.gaveUp}`
  useLayoutEffect(() => {
    const el = box.current
    if (!el || p.compact || p.rail) return
    const ro = new ResizeObserver(() => heights.set(shape, el.offsetHeight))
    ro.observe(el)
    return () => ro.disconnect()
  }, [shape, p.compact, p.rail])
  const shown: Phase = p.switching ? 'on' : phase
  const blocked = !!p.blocked && phase === 'off' && !p.linkLost
  const retrying = !!p.retrying && phase === 'off' && !p.linkLost
  const keepsTrying = p.mode === 'vpn' ? t('TunRay keeps trying to turn VPN mode back on.') : t('TunRay keeps trying to connect again.')

  const title = p.linkLost ? t('Reconnecting to the engine…') : p.serviceLost && phase === 'on' ? t('Checking VPN mode…') : phase === 'connecting' ? (p.switching ? t('Switching…') : t('Connecting…')) : phase === 'on' ? (p.mode === 'vpn' ? t('Protected') : t('Connected')) : blocked ? t('Traffic blocked') : t('Not protected')
  const serverSub = p.linkLost ? '' : phase === 'connecting' ? (stageLine(p.stage) ?? t('Checking it answers…')) : phase === 'on' ? `${server?.security === 'REALITY' ? 'REALITY' : server?.protocol ?? ''} · ${server?.transport ?? ''} · ${ms(p.verifiedMs ?? server?.delay ?? '–')}` : server ? (server.delay != null ? t('Ready · {ms} ms', { ms: server.delay }) : server.result === 'failed' ? t('Failed the last test') : t('Ready, not tested yet')) : t('Pick a server to connect')
  const internetSub = p.linkLost ? '' : phase === 'on' && server ? t('Through {name}', { name: server.name }) : blocked ? t('Blocked by the kill switch') : t('Directly from this PC')
  const mode = p.mode
  const head = (
    <div className="cm-head" aria-live="polite">
      {blocked ? <ShieldAlert size={14} className="glyph blocked" aria-hidden /> : <StateGlyph state={p.linkLost || phase === 'connecting' || (p.serviceLost && phase === 'on') ? 'connecting' : phase} />}
      <span className="cm-title">{title}</span>
      {phase === 'on' && !p.linkLost && !p.serviceLost && p.since && (
        <SessionClock className="cm-time" since={p.since} />
      )}
    </div>
  )

  if (p.rail) {
    const label = phase === 'on' ? t('Disconnect') : phase === 'connecting' ? t('Cancel') : t('Connect')
    const where = [server?.name, MODE_LABEL[mode]].filter(Boolean).join(' · ')
    return (
      <section className={`cm rail ${shown}${blocked ? ' blocked' : ''}`} aria-label={t('Connection')}>
        <ConflictRow rail conflicts={p.conflicts} />
        {head}
        {server && <span className="cm-where" title={where}>{server.name}</span>}
        <ModeMenu mode={mode} disabled={p.disabled || phase === 'connecting' || blocked} narrow onMode={p.onMode} />
        <button
          className={`cm-btn ${phase === 'on' ? 'stop' : phase === 'connecting' ? 'busy' : 'go'}`}
          aria-label={label}
          title={where ? `${label} · ${where}` : label}
          onClick={phase === 'off' ? p.onConnect : p.onDisconnect}
          disabled={p.linkLost || (phase === 'off' && (p.disabled || !server))}
        >
          {phase === 'connecting' ? <X size={18} aria-hidden /> : <Power size={18} aria-hidden />}
        </button>
        {blocked && (
          <button className="cm-lift" onClick={p.onDisconnect} title={t('Disconnect lifts the block, and traffic goes out directly.')}>
            {t('Disconnect')}
          </button>
        )}
        {retrying && (
          <button className="cm-lift" onClick={p.onDisconnect} title={keepsTrying}>
            {t('Stop trying')}
          </button>
        )}
      </section>
    )
  }

  if (p.compact)
    return (
      <section className={`cm compact ${shown}${blocked ? ' blocked' : ''}`} style={{ flex: `0 1 ${heights.get(shape) ?? 'auto'}${heights.has(shape) ? 'px' : ''}`, justifyContent: 'flex-end' }} aria-label={t('Connection')}>
        <ConflictRow conflicts={p.conflicts} />
        {head}
      </section>
    )

  return (
    <section ref={box} className={`cm ${shown}${blocked ? ' blocked' : ''}`} aria-label={t('Connection')}>
      <div className="cm-in" ref={top}>
        <ConflictRow conflicts={p.conflicts} />
        {head}
        {blocked && <p className="cm-block">{p.gaveUp ? t('TunRay stopped trying to reconnect. The internet stays blocked until you connect, disconnect or turn off the kill switch.') : t('The kill switch blocks traffic until VPN mode runs again.')}</p>}
        {retrying && <p className="cm-block">{keepsTrying}</p>}
        <ol className={`route ${p.linkLost ? 'off' : phase}`} aria-label={t('Traffic path')}>
          <li>
            <b>{phase === 'on' && mode === 'ports' ? t('Apps you set up') : t('This PC')}</b>
            {phase === 'on' && mode === 'ports' && !p.linkLost && <small>{t('Other apps go out directly')}</small>}
          </li>
          <li className="srv">
            <b><Fit text={server?.name ?? t('No server')} /></b>
            <small>{serverSub}</small>
          </li>
          <li>
            <b>{t('Internet')}</b>
            <small>{internetSub}</small>
            {p.newIp && !p.linkLost && (
              <button type="button" className="cw-more new-ip" disabled={p.newIp.running || p.disabled} onClick={p.newIp.run}>
                {p.newIp.running ? t('Changing…') : t('New IP')}
              </button>
            )}
          </li>
        </ol>
        {p.traffic && phase === 'on' && !p.linkLost && <LiveMeter on traffic={p.traffic} />}
      </div>
      <ModeMenu mode={mode} disabled={p.disabled || phase === 'connecting' || blocked} onMode={p.onMode} />
      {phase === 'on' ? (
        <button className="cm-btn stop" onClick={p.onDisconnect} disabled={p.linkLost}>
          <Power size={15} aria-hidden />
          {t('Disconnect')}
        </button>
      ) : phase === 'connecting' ? (
        <button className="cm-btn busy" onClick={p.onDisconnect}>
          <X size={15} aria-hidden />
          {t('Cancel')}
        </button>
      ) : blocked ? (
        <div className="cm-btns">
          <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
            {t('Connect')}
          </button>
          <button className="cm-btn stop" onClick={p.onDisconnect} title={t('Disconnect lifts the block, and traffic goes out directly.')}>
            {t('Disconnect')}
          </button>
        </div>
      ) : retrying ? (
        <div className="cm-btns">
          <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
            {t('Connect')}
          </button>
          <button className="cm-btn stop" onClick={p.onDisconnect}>
            {t('Stop trying')}
          </button>
        </div>
      ) : (
        <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
          <Power size={15} aria-hidden />
          {t('Connect')}
        </button>
      )}
    </section>
  )
}
