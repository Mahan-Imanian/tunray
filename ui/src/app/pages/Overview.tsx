// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo } from 'react'
import { toast } from 'sonner'
import { ArrowRight, Copy, CircleGauge, Loader2, Play, Power, RefreshCw, ShieldAlert, X, Zap } from 'lucide-react'
import { RES, SLOW_MS, fastestOf } from '../rows'
import { MODE_LABEL, fmtTime, modeOf, stageLine, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'
import { SessionClock } from '../SessionClock'
import { Sparkline } from './Sparkline'
import { StateGlyph } from '../controls'
import { mbps, ms, rate, size, t } from '../i18n'

export default function Overview({ ctx }: { ctx: PageCtx }) {
  const { snap, servers } = ctx
  const conn = snap?.conn
  const phase = conn?.phase ?? 'off'
  const on = phase === 'on'
  const unsure = ctx.linkLost || (on && ctx.serviceLost)
  // The kill switch blocks traffic until VPN mode runs again or the user disconnects.
  const blocked = phase === 'off' && !!conn?.blocked
  const retrying = phase === 'off' && !!conn?.retrying
  const live = servers.find((s) => s.id === conn?.live_id)
  const target = servers.find((s) => s.id === conn?.target_id)

  const fastest = useMemo(() => fastestOf(servers), [servers])
  // With nothing tested yet, the server used last still connects.
  const next = fastest ?? ctx.chosen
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
  const testing = snap?.testing && !snap.testing.background ? snap.testing : null

  const tr = ctx.traffic
  // Before the first reading, the engine's last totals stand in.
  const counted = tr.now ?? (conn?.traffic ? { up_per_sec: 0, down_per_sec: 0, ...conn.traffic } : null)
  const downPts = useMemo(() => tr.history.map((h) => ({ at: h.at, ms: h.down })), [tr.history])
  const upPts = useMemo(() => tr.history.map((h) => ({ at: h.at, ms: h.up })), [tr.history])

  const mode = [
    { k: t('Mode'), v: MODE_LABEL[modeOf(conn)] },
    { k: t('Routing'), v: snap?.routing_mode === 'global' ? t('Everything through the proxy') : snap?.rule_count ? (snap.rule_count === 1 ? t('1 rule, the rest through the proxy') : t('{n} rules, the rest through the proxy', { n: snap.rule_count })) : t('No rules, everything through the proxy') },
    { k: t('Engine'), v: snap?.core.verified ? `Xray ${snap.core.version}` : t('Not verified') },
  ]

  const copy = (text: string, what: string) => {
    void navigator.clipboard.writeText(text).then(() => toast.success(t('Copied {what}', { what })))
  }

  return (
    <div className="pg">
      <PageHead title={t('Overview')} sub={t('Connection, health and what your apps reach')} />
      <div className="ov">
        <section className={`card hero ${unsure ? '' : on ? 'on' : blocked ? 'blocked' : ''}`} aria-label={t('Connection')}>
          <div className="hero-top">
            {blocked && !unsure ? <ShieldAlert size={18} className="glyph blocked" aria-hidden /> : <StateGlyph state={unsure || phase === 'connecting' ? 'connecting' : on ? 'on' : 'off'} size={16} />}
            <div className="hero-title">{ctx.linkLost ? t('Reconnecting to the engine…') : unsure ? t('Checking VPN mode…') : on ? (modeOf(conn) === 'vpn' ? t('Protected') : t('Connected')) : phase === 'connecting' ? t('Connecting…') : blocked ? t('Traffic blocked') : t('Not protected')}</div>
            {on && !unsure && conn?.since && <SessionClock className="hero-time" since={conn.since} />}
            <div style={{ flex: 1 }} />
            {blocked && (
              <button className="btn ghost" onClick={ctx.disconnect} title={t('Disconnect lifts the block, and traffic goes out directly.')}>
                <Power size={15} aria-hidden />
                {t('Disconnect')}
              </button>
            )}
            {retrying && (
              <button className="btn ghost" onClick={ctx.disconnect}>
                <X size={15} aria-hidden />
                {t('Stop trying')}
              </button>
            )}
            {on ? (
              <button className="btn ghost" onClick={ctx.disconnect} disabled={ctx.linkLost}>
                <Power size={15} aria-hidden />
                {t('Disconnect')}
              </button>
            ) : phase === 'connecting' ? (
              <button className="btn ghost" onClick={ctx.disconnect}>
                {t('Cancel')}
              </button>
            ) : servers.length === 0 ? (
              <button className="btn primary" disabled={ctx.engineDown} onClick={ctx.addServers}>
                {t('Add servers')}
              </button>
            ) : (
              <button className="btn primary" disabled={!next || ctx.engineDown} onClick={() => next && ctx.connect(next.id, { auto: next === fastest })}>
                <Zap size={15} aria-hidden />
                {fastest ? t('Connect · fastest, {ms} ms', { ms: fastest.delay ?? '' }) : t('Connect')}
              </button>
            )}
          </div>
          {blocked && <p className="hero-block" role="status">{conn?.gave_up ? t('TunRay stopped trying to reconnect. The internet stays blocked until you connect, disconnect or turn off the kill switch.') : t('The kill switch blocks traffic until VPN mode runs again. Connect to try now, or disconnect to let traffic out directly.')}</p>}
          {retrying && <p className="hero-block" role="status">{modeOf(conn) === 'vpn' ? t('TunRay keeps trying to turn VPN mode back on.') : t('TunRay keeps trying to connect again.')}</p>}
          <ol className={`hroute ${ctx.linkLost ? 'off' : phase}`} aria-label={t('Traffic path')}>
            <li>
              <b>{on && modeOf(conn) === 'ports' ? t('Apps you set up') : t('This PC')}</b>
              {on && modeOf(conn) === 'ports' && !ctx.linkLost && <small>{t('Other apps go out directly')}</small>}
            </li>
            <li>
              <b>{(phase === 'connecting' ? target : undefined)?.name ?? live?.name ?? next?.name ?? t('No server')}</b>
              <small>{ctx.linkLost ? '' : on ? ms(live?.delay ?? conn?.verified_ms ?? '–') : phase === 'connecting' ? (lowerFirst(stageLine(conn?.stage)) ?? t('checking it answers…')) : fastest?.delay != null ? t('ready · {ms} ms', { ms: fastest.delay }) : !next ? t('add a server to connect') : next.result === 'failed' ? lowerFirst(t('Failed the last test')) : t('ready, not tested yet')}</small>
            </li>
            <li>
              <b>{t('Internet')}</b>
              <small>{ctx.linkLost ? '' : on && live ? t('through {name}', { name: live.name }) : blocked ? t('blocked by the kill switch') : t('directly from this PC')}</small>
            </li>
          </ol>
          <dl className="modes" aria-label={t('Effective mode')}>
            {mode.map((m) => (
              <div key={m.k}>
                <dt>{m.k}</dt>
                <dd>{m.v}</dd>
              </div>
            ))}
          </dl>
          {on && !unsure && live?.result === 'failed' && <p className="hero-block">{t("The last test failed, but you're still connected. Test again, or switch if sites don't load.")}</p>}
          {on && (
            <div className="hero-speed" aria-live="polite">
              <span className="hs-k">{t('Download speed')}</span>
              <b className="hs-v">{ctx.speed.running ? t('Measuring…') : live?.bps != null ? mbps(live.bps) : live?.speed ? t('failed') : '—'}</b>
              {!ctx.speed.running && live?.speed_at != null && <small>{t('Measured {time}', { time: fmtTime(live.speed_at) })}</small>}
              <button className="btn ghost small" disabled={ctx.speed.running || ctx.engineDown} onClick={ctx.speed.run}>
                {ctx.speed.running ? <Loader2 size={13} className="animate-spin" aria-hidden /> : <CircleGauge size={13} aria-hidden />}
                {t('Test speed')}
              </button>
            </div>
          )}
          {ctx.newIp && (
            <div className="hero-speed">
              <span className="hs-k">{t('WARP IP address')}</span>
              <b className="hs-v">{ctx.newIp.running ? t('Changing…') : (ctx.newIp.ip ?? '—')}</b>
              <button className="btn ghost small" disabled={ctx.newIp.running || ctx.engineDown} onClick={ctx.newIp.run}>
                <RefreshCw size={13} className={ctx.newIp.running ? 'animate-spin' : undefined} aria-hidden />
                {t('New IP')}
              </button>
            </div>
          )}
        </section>

        <section className="card" aria-label={t('Connection health')}>
          <div className="card-h">
            <h2>{t('Health')}</h2>
            <span className="card-note">{t('Checked every 30 s through your server')}</span>
          </div>
          {okPoints.length >= 2 ? (
            <>
              <div className="stats">
                <div>
                  <b>{ms(okPoints.at(-1)?.ms ?? '–')}</b>
                  <span>{t('Last check')}</span>
                </div>
                <div>
                  <b>{ms(avg ?? '–')}</b>
                  <span>{t('Average')}</span>
                </div>
                <div>
                  <b style={{ color: misses ? 'var(--md-warning)' : undefined }}>{misses}</b>
                  <span>{t('Missed checks')}</span>
                </div>
              </div>
              <Sparkline points={health} span={30 * 60_000} since={t('{n} min ago', { n: 30 })} />
            </>
          ) : (
            <div className="card-empty">{on ? t('The first checks arrive within a minute of connecting.') : t('Connect to see how your server holds up over time.')}</div>
          )}
          {on && (
            <div className="traffic" role="group" aria-label={t('Traffic')}>
              <div className="card-h">
                <h3>{t('Traffic')}</h3>
                <span className="card-note">{t('Counted on this PC since you connected')}</span>
              </div>
              {counted ? (
                <>
                  <div className="stats four" aria-live="off">
                    <div>
                      <b>{tr.now ? rate(counted.down_per_sec) : '–'}</b>
                      <span><i className="swatch" style={{ background: 'var(--accent-ink)' }} aria-hidden />{t('Download speed')}</span>
                    </div>
                    <div>
                      <b>{tr.now ? rate(counted.up_per_sec) : '–'}</b>
                      <span><i className="swatch" style={{ background: 'var(--org-t)' }} aria-hidden />{t('Upload speed')}</span>
                    </div>
                    <div>
                      <b>{size(counted.down_total)}</b>
                      <span>{t('Downloaded')}</span>
                    </div>
                    <div>
                      <b>{size(counted.up_total)}</b>
                      <span>{t('Uploaded')}</span>
                    </div>
                  </div>
                  {downPts.length >= 2 && (
                    <Sparkline
                      height={64}
                      span={60_000}
                      since={t('{n} s ago', { n: 60 })}
                      points={downPts}
                      format={rate}
                      floor={50_000}
                      name={t('Down')}
                      label={t('Speed over the last {n} seconds, download {down}, upload {up}', { n: downPts.length, down: rate(counted.down_per_sec), up: rate(counted.up_per_sec) })}
                      second={{ points: upPts, tone: '--org-t', name: t('Up') }}
                    />
                  )}
                </>
              ) : (
                <div className="card-empty">{t("Speeds show here a moment after connecting. OpenVPN servers aren't counted.")}</div>
              )}
            </div>
          )}
        </section>

        <div className="ov-side">
          <section className="card" aria-label={t('Servers')}>
            <div className="card-h">
              <h2>{t('Servers')}</h2>
              <span className="card-note">{lastTest ? t('Tested {time}', { time: fmtTime(lastTest) }) : t('Not tested yet')}</span>
            </div>
            <div className="bignums">
              {(['ok', 'slow', 'failed', 'untested'] as const).map((k) => (
                <div key={k}>
                  <b style={{ color: k === 'ok' && counts.ok ? RES.ok.fg : k === 'slow' && counts.slow ? RES.slow.fg : k === 'failed' && counts.failed ? RES.failed.fg : undefined }}>
                    {counts[k]}
                  </b>
                  <span>{RES[k].t}</span>
                </div>
              ))}
            </div>
            <div className="meter" role="img" aria-label={t('{ok} work, {slow} slow, {failed} failed, {untested} not tested', counts)}>
              {(['ok', 'slow', 'failed', 'untested'] as const).map((k) => (counts[k] ? <i key={k} style={{ flex: counts[k], background: k === 'untested' ? 'var(--fg-18)' : RES[k].fg }} /> : null))}
            </div>
            <div className="card-actions">
              <button className="btn ghost" onClick={ctx.testAll} disabled={testing != null || ctx.engineDown || servers.length === 0}>
                <Play size={14} aria-hidden />
                {testing ? t('Testing {done} of {total}', { done: testing.done, total: testing.total }) : t('Test all')}
              </button>
              <button className="btn link" onClick={() => ctx.go('servers')}>
                {t('Open servers')} <ArrowRight size={14} aria-hidden />
              </button>
            </div>
            {fastest && (
              <p className="card-note" style={{ marginTop: 10 }}>
                {t('Fastest:')} <b style={{ color: 'var(--t1)' }}>{fastest.name}</b> {t('at {ms} ms', { ms: fastest.delay ?? '' })}{fastest.delay! >= SLOW_MS ? ` ${t('(slow network today)')}` : ''}
              </p>
            )}
          </section>

          <section className="card" aria-label={t('Local ports')}>
            <div className="card-h">
              <h2>{t('Local ports')}</h2>
              <span className="card-note">{t('For apps you set up by hand')}</span>
            </div>
            <div className="endpoints">
              {(
                [
                  ['SOCKS5', 'socks5', conn?.socks],
                  ['HTTP', 'http', conn?.http],
                ] as const
              ).map(([label, scheme, addr]) => (
                <div className={`endpoint ${on && addr ? '' : 'idle'}`} key={label}>
                  <span className="ep-proto">{label}</span>
                  <code>{on && addr ? addr : t('opens when you connect')}</code>
                  <button className="btn ghost small" disabled={!on || !addr} onClick={() => addr && copy(conn?.auth ? `${scheme}://${conn.auth}@${addr}` : addr, t('{label} proxy URL', { label }))}>
                    <Copy size={13} aria-hidden />
                    {t('Copy URL')}
                  </button>
                </div>
              ))}
            </div>
            <p className="card-note" style={{ marginTop: 10 }}>{t("The copied URL carries the password, so other apps on this PC can't use the ports without it. It stays the same between runs.")}</p>
          </section>
        </div>

        <section className="card wide" aria-label={t('Top sites')}>
          <div className="card-h">
            <h2>{t('Top sites this session')}</h2>
            <button className="btn link" style={{ marginInlineStart: 'auto' }} onClick={() => ctx.go('activity')}>
              {t('Open activity')} <ArrowRight size={14} aria-hidden />
            </button>
          </div>
          {top.length ? (
            <ul className="toplist">
              {top.map((a) => (
                <li key={a.host}>
                  <span className="th">{a.host}</span>
                  <RoutePill route={a.outbound} />
                  <span className="tc">{a.count === 1 ? t('1 request') : t('{n} requests', { n: a.count })}</span>
                </li>
              ))}
            </ul>
          ) : (
            <div className="card-empty">{t('Sites your apps reach through the app show up here. This list stays on this computer.')}</div>
          )}
        </section>
      </div>
    </div>
  )
}

/** The route's small lines start in lower case. */
function lowerFirst(s: string | null) {
  return s && s.charAt(0).toLocaleLowerCase() + s.slice(1)
}
