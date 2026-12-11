// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useState } from 'react'
import { AlertTriangle, ArrowDown, ArrowUp, Monitor, Plug, Power, ShieldAlert, ShieldCheck } from 'lucide-react'
import { Choice, StateGlyph } from './controls'
import { SessionClock } from './SessionClock'
import { ms, rate, size, t } from './i18n'
import { Fit } from './Fit'
import { MODE_LABEL } from './pages/common'
import type { Row } from './rows'
import type { Conflict, Mode } from './types'
import type { TrafficState } from './useEngine'

type Phase = 'off' | 'connecting' | 'on'

function conflictLabel(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t('{name} is connected', { name: c.name })
  return t('Another app set a Windows proxy')
}

function conflictDetail(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t("Running TunRay on top of {name} can slow things down or send some traffic the wrong way. If {name}'s firewall or kill switch is on, VPN mode won't start at all. Disconnect {name} and this message goes away on its own.", { name: c.name })
  return t('Another app has set a Windows proxy. TunRay puts it back when you disconnect.')
}

function ConflictRow({ conflicts }: { conflicts: Conflict[] }) {
  const [open, setOpen] = useState(false)
  if (!conflicts.length) return null
  const main = conflicts.find((c) => c.kind === 'vpn_adapter') ?? conflicts[0]
  return (
    <div className="cw">
      <div className="cw-row">
        <AlertTriangle size={14} aria-hidden />
        <span>{conflictLabel(main)}</span>
        <button className="cw-more" aria-expanded={open} onClick={() => setOpen((v) => !v)}>
          {open ? t('Hide') : t('Details')}
        </button>
      </div>
      {open && (
        <div className="cw-detail">
          {conflicts.map((c) => (
            <p key={c.kind + c.name}>{conflictDetail(c)}</p>
          ))}
        </div>
      )}
    </div>
  )
}

/** Below this a direction counts as idle, so background chatter doesn't read as use. */
const IDLE = 2_000

function Trace({ history }: { history: TrafficState['history'] }) {
  const W = 200
  const H = 34
  const { down, up } = useMemo(() => {
    const pts = history.slice(-40)
    if (pts.length < 2) return { down: '', up: '' }
    // Scaled to the busiest moment, with a floor so a trickle stays a trickle.
    const max = Math.max(50_000, ...pts.map((p) => Math.max(p.down, p.up))) * 1.15
    const x = (i: number) => (i / (pts.length - 1)) * W
    const y = (v: number) => H - 2 - (v / max) * (H - 4)
    const path = (k: 'down' | 'up') => pts.map((p, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)},${y(p[k]).toFixed(1)}`).join('')
    return { down: path('down'), up: path('up') }
  }, [history])
  return (
    <svg className="lv-trace" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden>
      {down && <path className="dn-fill" d={`${down}L${W},${H}L0,${H}Z`} />}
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
            <span>{t('{n} received', { n: size(now.down_total) })}</span>
            <span>{t('{n} sent', { n: size(now.up_total) })}</span>
          </>
        ) : (
          <span>{t('Measuring speed…')}</span>
        )}
      </div>
    </div>
  )
}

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
  compact?: boolean
  /** Live speeds, shown above the mode while the full module is in sight. */
  traffic?: TrafficState
  onConnect: () => void
  onDisconnect: () => void
  onMode: (m: Mode) => void
}) {
  const { phase, server } = p
  const shown: Phase = p.switching ? 'on' : phase
  const blocked = !!p.blocked && phase === 'off' && !p.linkLost

  const title = p.linkLost ? t('Reconnecting to the engine…') : p.serviceLost && phase === 'on' ? t('Checking VPN mode…') : phase === 'connecting' ? (p.switching ? t('Switching…') : t('Connecting…')) : phase === 'on' ? (p.mode === 'ports' ? t('Connected') : t('Protected')) : blocked ? t('Traffic blocked') : t('Not protected')
  const serverSub = phase === 'connecting' ? t('Checking it answers…') : phase === 'on' ? `${server?.security === 'REALITY' ? 'REALITY' : server?.protocol ?? ''} · ${server?.transport ?? ''} · ${ms(p.verifiedMs ?? server?.delay ?? '–')}` : server ? (server.delay != null ? t('Ready · {ms} ms', { ms: server.delay }) : t('Ready, not tested yet')) : t('Pick a server to connect')
  const internetSub = phase === 'on' && server ? t('Through {name}', { name: server.name }) : blocked ? t('Blocked by the kill switch') : t('Directly from this PC')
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
    const warn = p.conflicts.find((c) => c.kind === 'vpn_adapter') ?? p.conflicts[0]
    // While blocked, the main button lifts the block. A server row still connects.
    const label = phase === 'on' || blocked ? t('Disconnect') : phase === 'connecting' ? t('Cancel') : t('Connect')
    const where = [server?.name, MODE_LABEL[mode]].filter(Boolean).join(' · ')
    return (
      <section className={`cm rail ${shown}${blocked ? ' blocked' : ''}`} aria-label={t('Connection')}>
        {warn && (
          <span className="cm-warn" role="img" aria-label={conflictLabel(warn)} title={`${conflictLabel(warn)}. ${conflictDetail(warn)}`}>
            <AlertTriangle size={16} />
          </span>
        )}
        {head}
        {server && <span className="cm-where" title={where}>{server.name}</span>}
        <button
          className={`cm-btn ${phase === 'on' || blocked ? 'stop' : phase === 'connecting' ? 'busy' : 'go'}`}
          aria-label={label}
          title={blocked ? t('Disconnect lifts the block, and traffic goes out directly.') : where ? `${label} · ${where}` : label}
          onClick={phase === 'off' && !blocked ? p.onConnect : p.onDisconnect}
          disabled={phase === 'off' && !blocked && (p.disabled || !server)}
        >
          {phase === 'connecting' ? <StateGlyph state="connecting" size={16} /> : <Power size={18} aria-hidden />}
        </button>
      </section>
    )
  }

  if (p.compact)
    return (
      <section className={`cm compact ${shown}${blocked ? ' blocked' : ''}`} aria-label={t('Connection')}>
        <ConflictRow conflicts={p.conflicts} />
        {head}
      </section>
    )

  return (
    <section className={`cm ${shown}${blocked ? ' blocked' : ''}`} aria-label={t('Connection')}>
      <ConflictRow conflicts={p.conflicts} />
      {head}
      {blocked && <p className="cm-block">{t('The kill switch blocks traffic until VPN mode runs again.')}</p>}
      <ol className={`route ${phase}`} aria-label={t('Traffic path')}>
        <li>
          <b>{t('This PC')}</b>
        </li>
        <li className="srv">
          <b><Fit text={server?.name ?? t('No server')} /></b>
          <small>{serverSub}</small>
        </li>
        <li>
          <b>{t('Internet')}</b>
          <small>{internetSub}</small>
        </li>
      </ol>
      {p.traffic && phase === 'on' && !p.linkLost && <LiveMeter on traffic={p.traffic} />}
      <Choice
        full
        label={t('Who uses the connection')}
        value={mode}
        disabled={p.disabled || phase === 'connecting' || blocked}
        onChange={(v) => p.onMode(v)}
        items={[
          { value: 'ports', label: <span className="seg" title={MODE_LABEL.ports}><Plug size={15} aria-hidden /><span>{MODE_LABEL.ports}</span></span> },
          { value: 'system', label: <span className="seg" title={MODE_LABEL.system}><Monitor size={15} aria-hidden /><span>{MODE_LABEL.system}</span></span> },
          { value: 'vpn', label: <span className="seg" title={MODE_LABEL.vpn}><ShieldCheck size={15} aria-hidden /><span>{MODE_LABEL.vpn}</span></span> },
        ]}
      />
      {phase === 'on' ? (
        <button className="cm-btn stop" onClick={p.onDisconnect}>
          <Power size={15} aria-hidden />
          {t('Disconnect')}
        </button>
      ) : phase === 'connecting' ? (
        <button className="cm-btn busy" onClick={p.onDisconnect}>
          <StateGlyph state="connecting" size={14} />
          {t('Cancel')}
        </button>
      ) : blocked ? (
        <div className="cm-btns">
          <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
            <Power size={15} aria-hidden />
            {t('Connect')}
          </button>
          <button className="cm-btn stop" onClick={p.onDisconnect} title={t('Disconnect lifts the block, and traffic goes out directly.')}>
            {t('Disconnect')}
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
