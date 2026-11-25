import { useState } from 'react'
import { AlertTriangle, Power } from 'lucide-react'
import { Choice, StateGlyph } from './controls'
import { useClock } from './useClock'
import { MODE_LABEL, fmtClock } from './pages/common'
import type { Row } from './rows'
import type { Conflict } from './types'

type Phase = 'off' | 'connecting' | 'on'

function conflictLabel(c: Conflict) {
  if (c.kind === 'vpn_adapter') return 'Another VPN is on'
  if (c.kind === 'proxy_app') return `${c.name} is also running`
  return 'Another app set a Windows proxy'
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
          {open ? 'Hide' : 'Details'}
        </button>
      </div>
      {open && (
        <div className="cw-detail">
          {conflicts.map((c) => (
            <p key={c.kind + c.name}>{c.detail}</p>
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
  systemProxy: boolean
  conflicts: Conflict[]
  disabled: boolean
  compact?: boolean
  onConnect: () => void
  onDisconnect: () => void
  onMode: (system: boolean) => void
}) {
  const { phase, server } = p
  const shown: Phase = p.switching ? 'on' : phase
  const now = useClock(phase === 'on')

  const title = phase === 'connecting' ? (p.switching ? 'Switching…' : 'Connecting…') : phase === 'on' ? 'Protected' : 'Not protected'
  const serverSub = phase === 'connecting' ? 'Checking it answers…' : phase === 'on' ? `${server?.security === 'REALITY' ? 'REALITY' : server?.protocol ?? ''} · ${server?.transport ?? ''} · ${p.verifiedMs ?? server?.delay ?? '–'} ms` : server ? (server.delay != null ? `Ready · ${server.delay} ms` : 'Ready, not tested yet') : 'Pick a server to connect'
  const internetSub = phase === 'on' && server ? `Through ${server.name}` : 'Directly from this PC'
  const mode = p.systemProxy ? 'system' : 'ports'
  const head = (
    <div className="cm-head" aria-live="polite">
      <StateGlyph state={phase === 'connecting' ? 'connecting' : phase} />
      <span className="cm-title">{title}</span>
      {phase === 'on' && p.since && (
        <time className="cm-time" aria-label="Connected for">
          {fmtClock(now - p.since)}
        </time>
      )}
    </div>
  )

  if (p.compact)
    return (
      <section className={`cm compact ${shown}`} aria-label="Connection">
        <ConflictRow conflicts={p.conflicts} />
        {head}
      </section>
    )

  return (
    <section className={`cm ${shown}`} aria-label="Connection">
      <ConflictRow conflicts={p.conflicts} />
      {head}
      <ol className={`route ${phase}`} aria-label="Traffic path">
        <li>
          <b>This PC</b>
        </li>
        <li className="srv">
          <b>{server?.name ?? 'No server'}</b>
          <small>{serverSub}</small>
        </li>
        <li>
          <b>Internet</b>
          <small>{internetSub}</small>
        </li>
      </ol>
      <Choice
        full
        label="Who uses the connection"
        value={mode}
        disabled={p.disabled || phase === 'connecting'}
        onChange={(v) => p.onMode(v === 'system')}
        items={[
          { value: 'ports', label: MODE_LABEL.ports },
          { value: 'system', label: MODE_LABEL.system },
        ]}
      />
      <p className="cm-hint">{mode === 'system' ? 'Browsers and most apps use it.' : 'Only apps set to use its ports.'}</p>
      {phase === 'on' ? (
        <button className="cm-btn stop" onClick={p.onDisconnect}>
          <Power size={15} aria-hidden />
          Disconnect
        </button>
      ) : phase === 'connecting' ? (
        <button className="cm-btn busy" disabled>
          <StateGlyph state="connecting" size={14} />
          Connecting…
        </button>
      ) : (
        <button className="cm-btn go" onClick={p.onConnect} disabled={p.disabled || !server}>
          <Power size={15} aria-hidden />
          Connect
        </button>
      )}
    </section>
  )
}
