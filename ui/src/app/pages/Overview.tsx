import { useMemo } from 'react'
import { Area, AreaChart, ResponsiveContainer, Tooltip, YAxis } from 'recharts'
import { toast } from 'sonner'
import { AlertTriangle, ArrowRight, Copy, Play, Power, Zap } from 'lucide-react'
import { RES, SLOW_MS } from '../rows'
import { MODE_LABEL, fmtClock, fmtTime, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'
import { useClock } from '../useClock'
import { StateGlyph } from '../controls'

export default function Overview({ ctx }: { ctx: PageCtx }) {
  const { snap, servers } = ctx
  const conn = snap?.conn
  const phase = conn?.phase ?? 'off'
  const on = phase === 'on'
  const live = servers.find((s) => s.id === conn?.live_id)
  const target = servers.find((s) => s.id === conn?.target_id)
  const now = useClock(on)

  const working = servers.filter((s) => s.result === 'ok' || s.result === 'slow')
  const fastest = [...working].sort((a, b) => (a.delay ?? 1e9) - (b.delay ?? 1e9))[0]
  const counts = {
    ok: servers.filter((s) => s.result === 'ok').length,
    slow: servers.filter((s) => s.result === 'slow').length,
    failed: servers.filter((s) => s.result === 'failed' || s.result === 'unsupported').length,
    untested: servers.filter((s) => s.result === 'untested').length,
  }
  const lastTest = Math.max(0, ...servers.map((s) => s.tested_at ?? 0))
  const health = snap?.health ?? []
  const okPoints = health.filter((h) => h.ms != null) as { at: number; ms: number }[]
  const avg = okPoints.length ? Math.round(okPoints.reduce((a, h) => a + h.ms, 0) / okPoints.length) : null
  const misses = health.length - okPoints.length
  const top = useMemo(() => [...ctx.activity.values()].filter((a) => a.outbound !== 'dns-out').sort((a, b) => b.count - a.count).slice(0, 6), [ctx.activity])
  const busy = snap?.testing != null

  const mode = [
    { k: 'Mode', v: conn?.system_proxy ? MODE_LABEL.system : MODE_LABEL.ports },
    { k: 'Routing', v: snap?.routing_mode === 'global' ? 'Everything through the proxy' : snap?.rule_count ? `${snap.rule_count} rule${snap.rule_count === 1 ? '' : 's'}, the rest through the proxy` : 'No rules, everything through the proxy' },
    { k: 'Engine', v: snap?.core.verified ? `Xray ${snap.core.version}` : 'Not verified' },
  ]

  const copy = (text: string, what: string) => {
    void navigator.clipboard.writeText(text).then(() => toast.success(`Copied ${what}`))
  }

  return (
    <div className="pg">
      <PageHead title="Overview" sub="Connection, health and what your apps reach" />
      <div className="ov">
        <section className={`card hero ${on ? 'on' : ''}`} aria-label="Connection">
          <div className="hero-top">
            <StateGlyph state={phase === 'connecting' ? 'connecting' : on ? 'on' : 'off'} size={16} />
            <div className="hero-title">{on ? 'Protected' : phase === 'connecting' ? 'Connecting…' : 'Not protected'}</div>
            {on && conn?.since && <time className="hero-time" aria-label="Connected for">{fmtClock(now - conn.since)}</time>}
            <div style={{ flex: 1 }} />
            {on ? (
              <button className="btn ghost" onClick={ctx.disconnect}>
                <Power size={15} aria-hidden />
                Disconnect
              </button>
            ) : (
              <button className="btn primary" disabled={!fastest || phase === 'connecting' || ctx.engineDown} onClick={() => fastest && ctx.connect(fastest.id)} title={fastest ? undefined : 'Test your servers first'}>
                <Zap size={15} aria-hidden />
                {fastest ? `Connect · fastest, ${fastest.delay} ms` : 'Connect · test servers first'}
              </button>
            )}
          </div>
          <ol className={`hroute ${phase}`} aria-label="Traffic path">
            <li>
              <b>This PC</b>
            </li>
            <li>
              <b>{(phase === 'connecting' ? target : undefined)?.name ?? live?.name ?? fastest?.name ?? 'No server'}</b>
              <small>{on ? `verified in ${conn?.verified_ms ?? '–'} ms` : phase === 'connecting' ? 'checking it answers…' : fastest?.delay != null ? `ready · ${fastest.delay} ms` : 'ready, not tested yet'}</small>
            </li>
            <li>
              <b>Internet</b>
              <small>{on && live ? `through ${live.name}` : 'directly from this PC'}</small>
            </li>
          </ol>
          <dl className="modes" aria-label="Effective mode">
            {mode.map((m) => (
              <div key={m.k}>
                <dt>{m.k}</dt>
                <dd>{m.v}</dd>
              </div>
            ))}
          </dl>
        </section>

        <section className="card" aria-label="Connection health">
          <div className="card-h">
            <h2>Health</h2>
            <span className="card-note">Checked every 30 s through your server</span>
          </div>
          {okPoints.length >= 2 ? (
            <>
              <div className="stats">
                <div>
                  <b>{okPoints.at(-1)?.ms ?? '–'} ms</b>
                  <span>Last check</span>
                </div>
                <div>
                  <b>{avg} ms</b>
                  <span>Average</span>
                </div>
                <div>
                  <b style={{ color: misses ? '#ffc266' : undefined }}>{misses}</b>
                  <span>Missed checks</span>
                </div>
              </div>
              <div className="spark" aria-hidden>
                <ResponsiveContainer width="100%" height="100%">
                  <AreaChart data={health.map((h) => ({ at: h.at, ms: h.ms }))} margin={{ top: 4, right: 0, bottom: 0, left: 0 }}>
                    <defs>
                      <linearGradient id="ov-fill" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0%" stopColor="#4c9dff" stopOpacity={0.35} />
                        <stop offset="100%" stopColor="#4c9dff" stopOpacity={0} />
                      </linearGradient>
                    </defs>
                    <YAxis hide domain={[0, (max: number) => Math.max(max * 1.2, 200)]} />
                    <Tooltip cursor={{ stroke: 'rgba(255,255,255,.2)' }} contentStyle={{ background: '#2a2a2e', border: '1px solid rgba(255,255,255,.12)', borderRadius: 8, fontSize: 12 }} labelFormatter={(_, p) => (p?.[0] ? fmtTime(p[0].payload.at) : '')} formatter={(v) => [v == null ? 'missed' : `${v} ms`, 'Delay']} />
                    <Area type="monotone" dataKey="ms" stroke="#4c9dff" strokeWidth={2} fill="url(#ov-fill)" connectNulls={false} isAnimationActive={false} dot={false} />
                  </AreaChart>
                </ResponsiveContainer>
              </div>
            </>
          ) : (
            <div className="card-empty">{on ? 'The first checks arrive within a minute of connecting.' : 'Connect to see how your server holds up over time.'}</div>
          )}
        </section>

        <section className="card" aria-label="Servers">
          <div className="card-h">
            <h2>Servers</h2>
            <span className="card-note">{lastTest ? `Tested ${fmtTime(lastTest)}` : 'Not tested yet'}</span>
          </div>
          <div className="bignums">
            {(['ok', 'slow', 'failed', 'untested'] as const).map((k) => (
              <div key={k}>
                <b style={{ color: k === 'ok' && counts.ok ? RES.ok.fg : k === 'slow' && counts.slow ? RES.slow.fg : k === 'failed' && counts.failed ? RES.failed.fg : undefined }}>
                  {k === 'failed' && counts.failed > 0 && <AlertTriangle size={16} aria-hidden style={{ marginRight: 4, verticalAlign: -1 }} />}
                  {counts[k]}
                </b>
                <span>{RES[k].t}</span>
              </div>
            ))}
          </div>
          <div className="meter" role="img" aria-label={`${counts.ok} work, ${counts.slow} slow, ${counts.failed} failed, ${counts.untested} not tested`}>
            {(['ok', 'slow', 'failed', 'untested'] as const).map((k) => (counts[k] ? <i key={k} style={{ flex: counts[k], background: k === 'untested' ? 'rgba(255,255,255,.18)' : RES[k].fg }} /> : null))}
          </div>
          <div className="card-actions">
            <button className="btn ghost" onClick={ctx.testAll} disabled={busy || ctx.engineDown || servers.length === 0}>
              <Play size={14} aria-hidden />
              {busy ? `Testing ${snap?.testing?.done ?? 0} of ${snap?.testing?.total ?? 0}` : 'Test all'}
            </button>
            <button className="btn link" onClick={() => ctx.go('servers')}>
              Open servers <ArrowRight size={14} aria-hidden />
            </button>
          </div>
          {fastest && (
            <p className="card-note" style={{ marginTop: 10 }}>
              Fastest: <b style={{ color: 'var(--t1)' }}>{fastest.name}</b> at {fastest.delay} ms{fastest.delay! >= SLOW_MS ? ' (slow network today)' : ''}
            </p>
          )}
        </section>

        <section className="card wide" aria-label="Top sites">
          <div className="card-h">
            <h2>Top sites this session</h2>
            <button className="btn link" style={{ marginLeft: 'auto' }} onClick={() => ctx.go('activity')}>
              Open activity <ArrowRight size={14} aria-hidden />
            </button>
          </div>
          {top.length ? (
            <ul className="toplist">
              {top.map((a) => (
                <li key={a.host}>
                  <span className="th">{a.host}</span>
                  <RoutePill route={a.outbound} />
                  <span className="tc">{a.count} request{a.count === 1 ? '' : 's'}</span>
                </li>
              ))}
            </ul>
          ) : (
            <div className="card-empty">Sites your apps reach through the app show up here. This list stays on this computer.</div>
          )}
        </section>

        <section className="card" aria-label="Local ports">
          <div className="card-h">
            <h2>Local ports</h2>
            <span className="card-note">Copy includes the password</span>
          </div>
          {on && conn?.socks ? (
            <div className="grp ports">
              {[
                ['SOCKS5', conn.socks],
                ['HTTP', conn.http ?? ''],
              ].map(([k, v]) => (
                <div className="kv" key={k}>
                  <span>{k}</span>
                  <span className="mono">
                    {v}
                    <button className="icon-btn" onClick={() => copy(conn.auth ? `${k === 'HTTP' ? 'http' : 'socks5'}://${conn.auth}@${v}` : v, `${k} proxy URL`)} aria-label={`Copy the ${k} proxy URL with its password`}>
                      <Copy size={13} />
                    </button>
                  </span>
                </div>
              ))}
            </div>
          ) : (
            <div className="card-empty">Ports open while connected. They ask for a password, so other apps on this PC can't use them silently.</div>
          )}
        </section>
      </div>
    </div>
  )
}
