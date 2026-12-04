// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useMemo, useState } from 'react'
import { AnimatePresence, LayoutGroup, motion, useReducedMotion } from 'motion/react'
import { Activity, ChevronRight, Gauge, House, Layers, Link2, Play, Plus, Power, Route, Search, Server as ServerIcon } from 'lucide-react'
import type { DirectionProps } from './Directions'
import { filterServers, listKeys, useConnection, useTesting, type Filter } from './shared'
import type { Server } from '@/data'

const CSS = `
.ap { --accent:#0091FF; --label:rgba(255,255,255,.85); --label2:rgba(255,255,255,.55); --label3:rgba(255,255,255,.25); --sep:rgba(255,255,255,.1);
  --win:#1e1e1e; --group:rgba(255,255,255,.05); --glass:rgba(44,44,46,.72); --green:#30D158; --orange:#FF9F0A; --red:#FF453A;
  font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","Inter Variable","Segoe UI Variable Text",sans-serif; font-size:13px; line-height:16px; letter-spacing:-.08px;
  color:var(--label); background:#151517; height:100%; display:flex; gap:0; padding:8px; }
.ap * { box-sizing:border-box; }
.ap :focus-visible { outline:3px solid color-mix(in srgb, var(--accent) 55%, transparent); outline-offset:1px; border-radius:6px; }
.ap .side { width:220px; flex:none; border-radius:16px; background:var(--glass); backdrop-filter:blur(40px) saturate(1.6); -webkit-backdrop-filter:blur(40px) saturate(1.6);
  box-shadow:inset 0 0 0 .5px rgba(255,255,255,.12), 0 8px 30px rgba(0,0,0,.35); display:flex; flex-direction:column; padding:10px 10px 12px; }
.ap .side h6 { font-size:11px; line-height:14px; letter-spacing:.06px; font-weight:600; color:var(--label3); margin:14px 8px 4px; text-transform:none; }
.ap .nav { display:flex; align-items:center; gap:8px; height:28px; padding:0 8px; border-radius:7px; color:var(--label); cursor:default; border:0; background:none; width:100%; font:inherit; text-align:left; }
.ap .nav svg { width:16px; height:16px; color:var(--accent); }
.ap .nav[aria-current] { background:rgba(255,255,255,.1); }
.ap .nav .n { margin-left:auto; color:var(--label2); font-variant-numeric:tabular-nums; }
.ap .main { flex:1; min-width:0; display:flex; flex-direction:column; }
.ap .bar { height:52px; display:flex; align-items:center; gap:12px; padding:0 12px 0 20px; }
.ap .bar h1 { font-size:15px; line-height:20px; letter-spacing:-.23px; font-weight:700; margin:0; }
.ap .bar .sub { font-size:11px; line-height:14px; color:var(--label2); }
.ap .capsule { display:flex; align-items:center; height:32px; border-radius:16px; background:var(--glass); backdrop-filter:blur(30px); box-shadow:inset 0 0 0 .5px rgba(255,255,255,.12); padding:0 4px; }
.ap .ib { width:32px; height:28px; display:grid; place-items:center; border:0; background:none; color:var(--label); border-radius:14px; cursor:default; }
.ap .ib:hover { background:rgba(255,255,255,.08); }
.ap .ib svg { width:16px; height:16px; }
.ap .search { display:flex; align-items:center; gap:6px; height:28px; width:220px; border-radius:14px; background:rgba(255,255,255,.07); padding:0 10px; color:var(--label2); box-shadow:inset 0 0 0 .5px rgba(255,255,255,.08); }
.ap .search input { flex:1; min-width:0; background:none; border:0; outline:none; color:var(--label); font:inherit; }
.ap .prom { height:28px; padding:0 14px; border-radius:14px; border:0; background:var(--accent); color:#fff; font:inherit; font-weight:600; display:flex; align-items:center; gap:6px; cursor:default; }
.ap .prom.off { background:rgba(255,255,255,.12); color:var(--label); }
.ap .seg { margin:4px auto 12px; display:inline-grid; grid-auto-flow:column; padding:2px; border-radius:9px; background:rgba(255,255,255,.07); position:relative; }
.ap .seg button { position:relative; z-index:1; height:24px; padding:0 14px; border:0; background:none; color:var(--label); font:inherit; cursor:default; border-radius:7px; }
.ap .seg .thumb { position:absolute; inset:0; border-radius:7px; background:rgba(255,255,255,.16); box-shadow:0 1px 2px rgba(0,0,0,.3); z-index:0; }
.ap .body { flex:1; min-height:0; display:flex; gap:20px; padding:0 20px 16px; }
.ap .list { flex:1; min-width:0; overflow:auto; border-radius:12px; background:var(--group); outline:none; }
.ap .row { position:relative; display:grid; grid-template-columns:32px minmax(0,1fr) auto auto 14px; align-items:center; gap:12px; height:52px; padding:0 14px; cursor:default; }
.ap .row + .row::before { content:""; position:absolute; top:0; left:58px; right:0; height:.5px; background:var(--sep); }
.ap .row .hl { position:absolute; inset:2px 6px; border-radius:8px; background:var(--accent); z-index:0; }
.ap .row > *:not(.hl) { position:relative; z-index:1; }
.ap .flag { width:32px; height:32px; border-radius:8px; display:grid; place-items:center; font-size:11px; font-weight:700; background:rgba(255,255,255,.1); color:var(--label); }
.ap .t1 { font-weight:600; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.ap .t2 { font-size:11px; line-height:14px; color:var(--label2); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.ap .ms { font-variant-numeric:tabular-nums; color:var(--label2); }
.ap .dot { width:8px; height:8px; border-radius:50%; }
.ap .row[aria-selected="true"] .t2, .ap .row[aria-selected="true"] .ms, .ap .row[aria-selected="true"] .chev { color:rgba(255,255,255,.8); }
.ap .row[aria-selected="true"] .flag { background:rgba(255,255,255,.22); color:#fff; }
.ap .chev { color:var(--label3); width:14px; height:14px; }
.ap .insp { width:300px; flex:none; overflow:auto; display:flex; flex-direction:column; gap:16px; }
.ap .hero { display:flex; flex-direction:column; align-items:center; gap:8px; padding:20px 12px 4px; text-align:center; }
.ap .hero .big { width:56px; height:56px; border-radius:14px; display:grid; place-items:center; font-size:17px; font-weight:700; background:rgba(255,255,255,.1); }
.ap .hero h2 { font-size:22px; line-height:26px; font-weight:700; margin:0; letter-spacing:.35px; }
.ap .grp { border-radius:12px; background:var(--group); }
.ap .grp .r { display:flex; justify-content:space-between; gap:12px; height:36px; align-items:center; padding:0 14px; position:relative; }
.ap .grp .r + .r::before { content:""; position:absolute; top:0; left:14px; right:0; height:.5px; background:var(--sep); }
.ap .grp .r span:first-child { color:var(--label2); }
.ap .grp .r span:last-child { font-variant-numeric:tabular-nums; text-align:right; }
.ap .gh { font-size:11px; line-height:14px; letter-spacing:.06px; color:var(--label2); margin:0 14px 6px; font-weight:600; }
.ap .big-btn { height:36px; border-radius:18px; border:0; font:inherit; font-size:15px; font-weight:600; letter-spacing:-.23px; display:flex; align-items:center; justify-content:center; gap:8px; width:100%; cursor:default; }
.ap .status { margin-top:auto; border-radius:12px; padding:10px; background:rgba(255,255,255,.06); display:flex; gap:10px; align-items:center; }
.ap .tog { width:38px; height:22px; border-radius:11px; background:rgba(255,255,255,.18); position:relative; border:0; flex:none; cursor:default; }
.ap .tog[aria-checked="true"] { background:var(--green); }
.ap .tog span { position:absolute; top:2px; left:2px; width:18px; height:18px; border-radius:50%; background:#fff; box-shadow:0 1px 3px rgba(0,0,0,.35); }
.ap .prog { height:3px; border-radius:2px; background:rgba(255,255,255,.1); margin:0 20px 10px; overflow:hidden; }
.ap .prog i { display:block; height:100%; background:var(--accent); }
`

const SPRING = { type: 'spring' as const, visualDuration: 0.5, bounce: 0.15 }
const statusColor = (s: Server) => (s.result === 'ok' ? 'var(--green)' : s.result === 'slow' ? 'var(--orange)' : s.result === 'failed' ? 'var(--red)' : 'var(--label3)')
const statusText = (s: Server) => (s.result === 'ok' ? 'Works' : s.result === 'slow' ? 'Slow' : s.result === 'failed' ? 'Failed' : 'Not tested')

export default function Apple({ servers }: DirectionProps) {
  const reduce = useReducedMotion()
  const spring = reduce ? { duration: 0 } : SPRING
  const [filter, setFilter] = useState<Filter>('all')
  const [q, setQ] = useState('')
  const [sel, setSel] = useState('de-fra-01')
  const { state, liveId, connect } = useConnection('de-fra-01')
  const test = useTesting()
  const rows = useMemo(() => filterServers(servers, filter, q), [servers, filter, q])
  const cur = servers.find((s) => s.id === sel) ?? rows[0]
  const live = servers.find((s) => s.id === liveId)
  const on = state === 'on'

  const segs: [Filter, string][] = [
    ['all', 'All'],
    ['working', 'Working'],
    ['fastest', 'Fastest'],
    ['failed', 'Failed'],
  ]

  return (
    <div className="ap">
      <style>{CSS}</style>
      <aside className="side" aria-label="Sidebar">
        <h6 style={{ marginTop: 6 }}>Library</h6>
        {[
          [ServerIcon, 'Servers', servers.length, true],
          [House, 'Overview', null, false],
          [Route, 'Rules', null, false],
          [Activity, 'Activity', null, false],
        ].map(([I, t, n, cur2]) => {
          const Icon = I as typeof House
          return (
            <button key={t as string} className="nav" aria-current={cur2 ? 'page' : undefined}>
              <Icon />
              {t as string}
              {n != null && <span className="n">{n as number}</span>}
            </button>
          )
        })}
        <h6>Subscriptions</h6>
        {['Main subscription', 'Backup provider', 'Added by hand'].map((g) => (
          <button key={g} className="nav">
            <Link2 />
            {g}
            <span className="n">{servers.filter((s) => s.group === g).length}</span>
          </button>
        ))}
        <div className="status">
          <button className="tog" role="switch" aria-checked={on} aria-label="Connection" onClick={() => cur && connect(on ? liveId : cur.id)}>
            <motion.span layout transition={spring} style={{ left: on ? 18 : 2 }} />
          </button>
          <div style={{ minWidth: 0 }}>
            <div className="t1">{on && live ? live.city : state === 'connecting' ? 'Connecting…' : 'Off'}</div>
            <div className="t2">{on && live ? `${live.name} · ${live.real ?? '–'} ms` : 'Not protected'}</div>
          </div>
        </div>
      </aside>

      <main className="main">
        <header className="bar">
          <div>
            <h1>Servers</h1>
            <div className="sub">
              {servers.length} servers · {servers.filter((s) => s.result === 'ok').length} working
            </div>
          </div>
          <div style={{ flex: 1 }} />
          <div className="capsule">
            <button className="ib" aria-label="Test all servers" onClick={test.start}>
              <Play />
            </button>
            <button className="ib" aria-label="Add servers">
              <Plus />
            </button>
          </div>
          <label className="search">
            <Search size={14} />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search" aria-label="Search servers" />
          </label>
        </header>

        <div style={{ textAlign: 'center' }}>
          <LayoutGroup id="ap-seg">
            <div className="seg" role="radiogroup" aria-label="Show">
              {segs.map(([id, t]) => (
                <button key={id} role="radio" aria-checked={filter === id} onClick={() => setFilter(id)}>
                  {filter === id && <motion.span layoutId="ap-thumb" className="thumb" transition={spring} />}
                  <span style={{ position: 'relative' }}>{t}</span>
                </button>
              ))}
            </div>
          </LayoutGroup>
        </div>
        <AnimatePresence>
          {test.testing && (
            <motion.div className="prog" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
              <i style={{ width: `${test.progress}%` }} />
            </motion.div>
          )}
        </AnimatePresence>

        <div className="body">
          <div
            className="list"
            role="listbox"
            aria-label="Servers"
            tabIndex={0}
            onKeyDown={(e) =>
              listKeys(
                e,
                rows.map((r) => r.id),
                sel,
                setSel,
                connect,
              )
            }
          >
            <LayoutGroup id="ap-list">
              {rows.map((s) => {
                const isSel = s.id === sel
                return (
                  <motion.div layout="position" transition={spring} key={s.id} className="row" role="option" aria-selected={isSel} onClick={() => setSel(s.id)} onDoubleClick={() => connect(s.id)}>
                    {isSel && <motion.span layoutId="ap-hl" className="hl" transition={spring} />}
                    <span className="flag">{s.code}</span>
                    <span style={{ minWidth: 0 }}>
                      <div className="t1">
                        {s.name}
                        {on && liveId === s.id && <span style={{ marginLeft: 8, fontWeight: 500, color: isSel ? '#fff' : 'var(--green)', fontSize: 11 }}>Connected</span>}
                      </div>
                      <div className="t2">
                        {s.city} · {s.protocol} {s.security === 'REALITY' ? 'REALITY' : s.transport}
                      </div>
                    </span>
                    <span className="ms">{s.real != null ? `${s.real} ms` : '—'}</span>
                    <span className="dot" style={{ background: isSel ? '#fff' : statusColor(s) }} aria-label={statusText(s)} />
                    <ChevronRight className="chev" />
                  </motion.div>
                )
              })}
            </LayoutGroup>
          </div>

          <aside className="insp" aria-label="Server details">
            <AnimatePresence mode="wait" initial={false}>
              {cur && (
                <motion.div key={cur.id} initial={{ opacity: 0, y: reduce ? 0 : 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={reduce ? { duration: 0 } : { duration: 0.22 }} style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
                  <div className="hero">
                    <div className="big">{cur.code}</div>
                    <h2>{cur.name}</h2>
                    <div className="t2" style={{ fontSize: 13, lineHeight: '16px' }}>
                      {cur.city}, {cur.country}
                    </div>
                  </div>
                  <motion.button
                    whileTap={reduce ? undefined : { scale: 0.97 }}
                    transition={spring}
                    className="big-btn"
                    onClick={() => connect(cur.id)}
                    style={{ background: on && liveId === cur.id ? 'rgba(255,255,255,.12)' : 'var(--accent)', color: '#fff' }}
                  >
                    <Power size={16} />
                    {on && liveId === cur.id ? 'Disconnect' : state === 'connecting' && liveId === cur.id ? 'Connecting…' : 'Connect'}
                  </motion.button>
                  <div>
                    <div className="gh">Status</div>
                    <div className="grp">
                      <div className="r"><span>Result</span><span style={{ color: statusColor(cur) }}>{statusText(cur)}</span></div>
                      <div className="r"><span>Delay</span><span>{cur.real != null ? `${cur.real} ms` : '—'}</span></div>
                      <div className="r"><span>Ping</span><span>{cur.ping != null ? `${cur.ping} ms` : '—'}</span></div>
                      {cur.reason && <div className="r" style={{ height: 'auto', padding: '10px 14px' }}><span style={{ color: 'var(--red)' }}>{cur.reason}</span></div>}
                    </div>
                  </div>
                  <div>
                    <div className="gh">Configuration</div>
                    <div className="grp">
                      <div className="r"><span>Protocol</span><span>{cur.protocol}</span></div>
                      <div className="r"><span>Transport</span><span>{cur.transport}</span></div>
                      <div className="r"><span>Security</span><span>{cur.security}</span></div>
                      <div className="r"><span>SNI</span><span>{cur.sni}</span></div>
                      <div className="r"><span>Port</span><span>{cur.port}</span></div>
                    </div>
                  </div>
                  <div>
                    <div className="gh">Group</div>
                    <div className="grp">
                      <div className="r"><span><Layers size={13} style={{ verticalAlign: -2, marginRight: 6 }} />{cur.group}</span><span><Gauge size={13} /></span></div>
                    </div>
                  </div>
                </motion.div>
              )}
            </AnimatePresence>
          </aside>
        </div>
      </main>
    </div>
  )
}
