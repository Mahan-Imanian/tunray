import { useState } from 'react'
import { AlertTriangle, Monitor, Plug, Power, ShieldCheck } from 'lucide-react'
import { Choice, StateGlyph } from './controls'
import { SessionClock } from './SessionClock'
import { ms, t } from './i18n'
import { Fit } from './Fit'
import { MODE_LABEL } from './pages/common'
import type { Row } from './rows'
import type { Conflict, Mode } from './types'

type Phase = 'off' | 'connecting' | 'on'

function conflictLabel(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t('{name} is connected', { name: c.name })
  return t('Another app set a Windows proxy')
}

function conflictDetail(c: Conflict) {
  if (c.kind === 'vpn_adapter') return t("Using TunRay over another VPN can slow traffic or send it the wrong way, and VPN mode can't start while it's on. Disconnect it there; this warning goes away by itself.")
  return t('Another app has set a Windows proxy. TunRay puts it back when you disconnect.')
}

/** The most important warning in the app, so it gets a row of its own with the details one click away. */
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

/**
 * The connection, drawn as the path traffic takes: this PC, the server, the internet.
 * One explicit button connects; the mode control only chooses who uses the connection.
 * On Overview, which shows the full route itself, the sidebar keeps only a compact status row.
 */
export function ConnModule(p: {
  phase: Phase
  switching: boolean
  server: Row | undefined
  verifiedMs: number | null | undefined
  since: number | null | undefined
  mode: Mode
  conflicts: Conflict[]
  disabled: boolean
  compact?: boolean
  onConnect: () => void
  onDisconnect: () => void
  onMode: (m: Mode) => void
}) {
  const { phase, server } = p
  const shown: Phase = p.switching ? 'on' : phase

  const title = phase === 'connecting' ? (p.switching ? t('Switching…') : t('Connecting…')) : phase === 'on' ? t('Protected') : t('Not protected')
  const serverSub = phase === 'connecting' ? t('Checking it answers…') : phase === 'on' ? `${server?.security === 'REALITY' ? 'REALITY' : server?.protocol ?? ''} · ${server?.transport ?? ''} · ${ms(p.verifiedMs ?? server?.delay ?? '–')}` : server ? (server.delay != null ? t('Ready · {ms} ms', { ms: server.delay }) : t('Ready, not tested yet')) : t('Pick a server to connect')
  const internetSub = phase === 'on' && server ? t('Through {name}', { name: server.name }) : t('Directly from this PC')
  const mode = p.mode
  const head = (
    <div className="cm-head" aria-live="polite">
      <StateGlyph state={phase === 'connecting' ? 'connecting' : phase} />
      <span className="cm-title">{title}</span>
      {phase === 'on' && p.since && (
        <SessionClock className="cm-time" since={p.since} />
      )}
    </div>
  )

  if (p.compact)
    return (
      <section className={`cm compact ${shown}`} aria-label={t('Connection')}>
        <ConflictRow conflicts={p.conflicts} />
        {head}
      </section>
    )

  return (
    <section className={`cm ${shown}`} aria-label={t('Connection')}>
      <ConflictRow conflicts={p.conflicts} />
      {head}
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
      <Choice
        full
        label={t('Who uses the connection')}
        value={mode}
        disabled={p.disabled || phase === 'connecting'}
        onChange={(v) => p.onMode(v)}
        items={[
          { value: 'ports', label: <span className="seg" title={MODE_LABEL.ports}><Plug size={15} aria-hidden /><span>{t('Apps')}</span></span> },
          { value: 'system', label: <span className="seg" title={MODE_LABEL.system}><Monitor size={15} aria-hidden /><span>{MODE_LABEL.system}</span></span> },
          { value: 'vpn', label: <span className="seg" title={t('VPN mode')}><ShieldCheck size={15} aria-hidden /><span>{MODE_LABEL.vpn}</span></span> },
        ]}
      />
      <p className="cm-hint">{mode === 'vpn' ? t('Every app, through a virtual adapter.') : mode === 'system' ? t('Browsers and most apps use it.') : t('Only apps set to use its ports.')}</p>
      {phase === 'on' ? (
        <button className="cm-btn stop" onClick={p.onDisconnect}>
          <Power size={15} aria-hidden />
          {t('Disconnect')}
        </button>
      ) : phase === 'connecting' ? (
        <button className="cm-btn busy" disabled>
          <StateGlyph state="connecting" size={14} />
          {t('Connecting…')}
        </button>
      ) : (
        <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
          <Power size={15} aria-hidden />
          {t('Connect')}
        </button>
      )}
    </section>
  )
}
