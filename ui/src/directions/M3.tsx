// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import '@fontsource-variable/roboto-flex'
import { useMemo, useState } from 'react'
import { AnimatePresence, LayoutGroup, motion, useReducedMotion } from 'motion/react'
import { Activity, Check, House, Link2, Play, Plus, Power, Route, Search, Server as ServerIcon, Settings } from 'lucide-react'
import { Hct, MaterialDynamicColors as C, SchemeTonalSpot, argbFromHex, hexFromArgb } from '@material/material-color-utilities'
import type { DirectionProps } from './Directions'
import { filterServers, listKeys, useConnection, useTesting, type Filter } from './shared'
import type { Server } from '@/data'

const ROLES = ['primary', 'onPrimary', 'primaryContainer', 'onPrimaryContainer', 'secondaryContainer', 'onSecondaryContainer', 'tertiaryContainer', 'onTertiaryContainer', 'surface', 'surfaceContainerLowest', 'surfaceContainerLow', 'surfaceContainer', 'surfaceContainerHigh', 'surfaceContainerHighest', 'onSurface', 'onSurfaceVariant', 'outline', 'outlineVariant', 'error', 'errorContainer', 'onErrorContainer', 'secondary'] as const

function schemeVars(seed: string, dark: boolean) {
  const scheme = new SchemeTonalSpot(Hct.fromInt(argbFromHex(seed)), dark, 0)
  const out: Record<string, string> = {}
  for (const r of ROLES) {
    const dc = (C as unknown as Record<string, { getArgb: (s: SchemeTonalSpot) => number }>)[r]
    out[`--md-${r.replace(/[A-Z]/g, (m) => '-' + m.toLowerCase())}`] = hexFromArgb(dc.getArgb(scheme))
  }
  return out
}

const CSS = `
.m3 { font-family:"Roboto Flex Variable","Roboto",system-ui,sans-serif; height:100%; display:flex; background:var(--md-surface); color:var(--md-on-surface); font-size:14px; line-height:20px; letter-spacing:.25px; }
.m3 * { box-sizing:border-box; }
.m3 button { font:inherit; color:inherit; }
.m3 :focus-visible { outline:3px solid var(--md-secondary); outline-offset:2px; }
.m3 .st { position:relative; overflow:hidden; }
.m3 .st::after { content:""; position:absolute; inset:0; background:currentColor; opacity:0; transition:opacity 150ms cubic-bezier(.2,0,0,1); pointer-events:none; border-radius:inherit; }
.m3 .st:hover::after { opacity:.08; }
.m3 .st:active::after { opacity:.10; }
.m3 .rail { width:96px; flex:none; display:flex; flex-direction:column; align-items:center; gap:4px; padding:20px 0; }
.m3 .fab { width:56px; height:56px; border-radius:16px; border:0; display:grid; place-items:center; background:var(--md-primary-container); color:var(--md-on-primary-container); margin-bottom:28px; cursor:pointer; box-shadow:0 1px 3px rgba(0,0,0,.3), 0 4px 8px 3px rgba(0,0,0,.15); }
.m3 .ri { display:flex; flex-direction:column; align-items:center; gap:4px; height:64px; width:80px; border:0; background:none; cursor:pointer; color:var(--md-on-surface-variant); font-size:12px; line-height:16px; font-weight:500; letter-spacing:.5px; }
.m3 .ri .ind { width:56px; height:32px; border-radius:16px; display:grid; place-items:center; position:relative; }
.m3 .ri[aria-current] { color:var(--md-on-surface); }
.m3 .ri .pill { position:absolute; inset:0; border-radius:16px; background:var(--md-secondary-container); }
.m3 .ri[aria-current] svg { color:var(--md-on-secondary-container); position:relative; }
.m3 .pane { flex:1; min-width:0; margin:12px 12px 12px 0; border-radius:28px; background:var(--md-surface-container-low); display:flex; flex-direction:column; overflow:hidden; }
.m3 .top { display:flex; align-items:center; gap:16px; padding:16px 24px 8px; }
.m3 .top h1 { font-size:28px; line-height:36px; font-weight:400; letter-spacing:0; margin:0; }
.m3 .sbar { flex:1; max-width:520px; height:56px; border-radius:28px; background:var(--md-surface-container-high); display:flex; align-items:center; gap:16px; padding:0 20px; color:var(--md-on-surface-variant); }
.m3 .sbar input { flex:1; min-width:0; border:0; outline:none; background:none; font:inherit; font-size:16px; letter-spacing:.5px; color:var(--md-on-surface); }
.m3 .chips { display:flex; gap:8px; padding:8px 24px 12px; }
.m3 .chip { height:32px; border-radius:8px; padding:0 16px; display:flex; align-items:center; gap:8px; border:1px solid var(--md-outline-variant); background:none; cursor:pointer; font-weight:500; letter-spacing:.1px; color:var(--md-on-surface-variant); }
.m3 .chip[aria-checked="true"] { border-color:transparent; background:var(--md-secondary-container); color:var(--md-on-secondary-container); padding-left:8px; }
.m3 .tbtn { height:40px; border-radius:20px; padding:0 24px 0 16px; border:0; display:flex; align-items:center; gap:8px; font-weight:500; letter-spacing:.1px; cursor:pointer; background:var(--md-secondary-container); color:var(--md-on-secondary-container); }
.m3 .body { flex:1; min-height:0; display:flex; gap:12px; padding:0 12px 12px; }
.m3 .list { flex:1; min-width:0; overflow:auto; border-radius:20px; background:var(--md-surface); padding:8px 0; outline:none; }
.m3 .li { height:72px; display:grid; grid-template-columns:40px minmax(0,1fr) auto; gap:16px; align-items:center; padding:0 24px 0 16px; cursor:pointer; position:relative; }
.m3 .li .sel { position:absolute; inset:2px 8px; border-radius:16px; background:var(--md-secondary-container); }
.m3 .li > *:not(.sel) { position:relative; }
.m3 .av { width:40px; height:40px; border-radius:20px; display:grid; place-items:center; background:var(--md-primary-container); color:var(--md-on-primary-container); font-weight:500; font-size:14px; }
.m3 .l1 { font-size:16px; line-height:24px; letter-spacing:.5px; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.m3 .l2 { color:var(--md-on-surface-variant); white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.m3 .trail { display:flex; align-items:center; gap:12px; color:var(--md-on-surface-variant); font-size:12px; line-height:16px; letter-spacing:.5px; font-weight:500; font-variant-numeric:tabular-nums; }
.m3 .assist { height:32px; border-radius:8px; padding:0 12px; display:inline-flex; align-items:center; gap:6px; font-weight:500; font-size:12px; letter-spacing:.5px; }
.m3 .side { width:360px; flex:none; overflow:auto; border-radius:20px; background:var(--md-surface); padding:24px; display:flex; flex-direction:column; gap:20px; }
.m3 .side h2 { font-size:24px; line-height:32px; font-weight:400; margin:0; }
.m3 .card { border-radius:12px; background:var(--md-surface-container-highest); padding:16px; }
.m3 .kv { display:flex; justify-content:space-between; padding:10px 0; border-bottom:1px solid var(--md-outline-variant); }
.m3 .kv:last-child { border-bottom:0; }
.m3 .kv span:first-child { color:var(--md-on-surface-variant); }
.m3 .xfab { height:56px; border-radius:16px; border:0; display:flex; align-items:center; justify-content:center; gap:12px; font-size:16px; font-weight:500; letter-spacing:.15px; cursor:pointer; width:100%; }
.m3 .lin { height:4px; border-radius:2px; background:var(--md-secondary-container); margin:0 24px 8px; overflow:hidden; }
.m3 .lin i { display:block; height:100%; border-radius:2px; background:var(--md-primary); }
.m3 .sw { width:52px; height:32px; border-radius:16px; border:2px solid var(--md-outline); background:var(--md-surface-container-highest); position:relative; cursor:pointer; flex:none; }
.m3 .sw[aria-checked="true"] { background:var(--md-primary); border-color:var(--md-primary); }
.m3 .sw span { position:absolute; top:50%; border-radius:50%; translate:0 -50%; }
`

const SPATIAL = { type: 'spring' as const, stiffness: 380, damping: 31 }
const SPATIAL_FAST = { type: 'spring' as const, stiffness: 800, damping: 34 }

const result = (s: Server) =>
  s.result === 'ok'
    ? { t: 'Works', bg: 'var(--md-tertiary-container)', fg: 'var(--md-on-tertiary-container)' }
    : s.result === 'slow'
      ? { t: 'Slow', bg: 'var(--md-secondary-container)', fg: 'var(--md-on-secondary-container)' }
      : s.result === 'failed'
        ? { t: 'Failed', bg: 'var(--md-error-container)', fg: 'var(--md-on-error-container)' }
        : { t: 'Not tested', bg: 'var(--md-surface-container-highest)', fg: 'var(--md-on-surface-variant)' }

export default function M3({ servers }: DirectionProps) {
  const reduce = useReducedMotion()
  const sp = reduce ? { duration: 0 } : SPATIAL
  const vars = useMemo(() => schemeVars('#1a73e8', true), [])
  const [filter, setFilter] = useState<Filter>('all')
  const [q, setQ] = useState('')
  const [sel, setSel] = useState('de-fra-01')
  const [nav, setNav] = useState('servers')
  const { state, liveId, connect } = useConnection('de-fra-01')
  const test = useTesting()
  const rows = useMemo(() => filterServers(servers, filter, q), [servers, filter, q])
  const cur = servers.find((s) => s.id === sel)
  const live = servers.find((s) => s.id === liveId)
  const on = state === 'on'

  return (
    <div className="m3" style={vars as React.CSSProperties}>
      <style>{CSS}</style>
      <nav className="rail" aria-label="Main">
        <motion.button whileTap={reduce ? undefined : { scale: 0.95 }} transition={SPATIAL_FAST} className="fab st" aria-label="Add servers">
          <Plus />
        </motion.button>
        <LayoutGroup id="m3-rail">
          {[
            ['servers', 'Servers', ServerIcon],
            ['overview', 'Overview', House],
            ['rules', 'Rules', Route],
            ['activity', 'Activity', Activity],
            ['settings', 'Settings', Settings],
          ].map(([id, label, I]) => {
            const Icon = I as typeof House
            const active = nav === id
            return (
              <button key={id as string} className="ri" aria-current={active ? 'page' : undefined} onClick={() => setNav(id as string)}>
                <span className="ind st">
                  {active && <motion.span layoutId="m3-pill" className="pill" transition={sp} />}
                  <Icon size={24} />
                </span>
                {label as string}
              </button>
            )
          })}
        </LayoutGroup>
        <div style={{ marginTop: 'auto', display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 6, fontSize: 12, fontWeight: 500, color: 'var(--md-on-surface-variant)' }}>
          <button className="sw" role="switch" aria-checked={on} aria-label="Connection" onClick={() => cur && connect(on ? liveId : cur.id)}>
            <motion.span
              layout
              transition={sp}
              style={{ left: on ? 22 : 6, width: on ? 24 : 16, height: on ? 24 : 16, background: on ? 'var(--md-on-primary)' : 'var(--md-outline)' }}
            />
          </button>
          {on ? 'On' : 'Off'}
        </div>
      </nav>

      <main className="pane">
        <div className="top">
          <h1>Servers</h1>
          <label className="sbar st">
            <Search size={24} />
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search servers" aria-label="Search servers" />
          </label>
          <div style={{ flex: 1 }} />
          <motion.button whileTap={reduce ? undefined : { scale: 0.96 }} transition={SPATIAL_FAST} className="tbtn st" onClick={test.start}>
            <Play size={18} />
            {test.testing ? 'Testing…' : 'Test all'}
          </motion.button>
        </div>
        <div className="chips" role="radiogroup" aria-label="Show">
          {(
            [
              ['all', 'All'],
              ['working', 'Working'],
              ['fastest', 'Fastest'],
              ['failed', 'Failed'],
            ] as [Filter, string][]
          ).map(([id, t]) => (
            <motion.button layout transition={sp} key={id} className="chip st" role="radio" aria-checked={filter === id} onClick={() => setFilter(id)}>
              <AnimatePresence initial={false}>
                {filter === id && (
                  <motion.span initial={{ width: 0, opacity: 0 }} animate={{ width: 18, opacity: 1 }} exit={{ width: 0, opacity: 0 }} transition={sp} style={{ display: 'inline-flex', overflow: 'hidden' }}>
                    <Check size={18} />
                  </motion.span>
                )}
              </AnimatePresence>
              {t}
            </motion.button>
          ))}
        </div>
        <AnimatePresence>
          {test.testing && (
            <motion.div className="lin" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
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
            <LayoutGroup id="m3-list">
              {rows.map((s) => {
                const r = result(s)
                const isSel = s.id === sel
                return (
                  <motion.div layout="position" transition={sp} key={s.id} className="li st" role="option" aria-selected={isSel} onClick={() => setSel(s.id)} onDoubleClick={() => connect(s.id)}>
                    {isSel && <motion.span layoutId="m3-sel" className="sel" transition={sp} />}
                    <span className="av">{s.code}</span>
                    <span style={{ minWidth: 0 }}>
                      <div className="l1">
                        {s.name}
                        {on && liveId === s.id && <span style={{ marginLeft: 8, fontSize: 12, fontWeight: 500, color: 'var(--md-primary)' }}>Connected</span>}
                      </div>
                      <div className="l2">
                        {s.city} · {s.protocol} {s.security === 'REALITY' ? 'REALITY' : s.transport}
                      </div>
                    </span>
                    <span className="trail">
                      {s.real != null ? `${s.real} ms` : '—'}
                      <span className="assist" style={{ background: r.bg, color: r.fg }}>
                        {r.t}
                      </span>
                    </span>
                  </motion.div>
                )
              })}
            </LayoutGroup>
          </div>

          <aside className="side" aria-label="Server details">
            <AnimatePresence mode="wait" initial={false}>
              {cur && (
                <motion.div key={cur.id} initial={{ opacity: 0, y: reduce ? 0 : 12 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={reduce ? { duration: 0 } : { type: 'spring', stiffness: 380, damping: 31 }} style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
                    <span className="av" style={{ width: 56, height: 56, borderRadius: 16, fontSize: 16 }}>
                      {cur.code}
                    </span>
                    <div>
                      <h2>{cur.name}</h2>
                      <div className="l2">
                        {cur.city}, {cur.country}
                      </div>
                    </div>
                  </div>
                  <motion.button
                    whileTap={reduce ? undefined : { scale: 0.97 }}
                    transition={SPATIAL_FAST}
                    className="xfab st"
                    onClick={() => connect(cur.id)}
                    style={on && liveId === cur.id ? { background: 'var(--md-surface-container-highest)', color: 'var(--md-on-surface)' } : { background: 'var(--md-primary)', color: 'var(--md-on-primary)' }}
                  >
                    <Power size={24} />
                    {on && liveId === cur.id ? 'Disconnect' : state === 'connecting' && liveId === cur.id ? 'Connecting…' : 'Connect'}
                  </motion.button>
                  {cur.reason && (
                    <div className="card" style={{ background: 'var(--md-error-container)', color: 'var(--md-on-error-container)' }}>
                      {cur.reason}
                    </div>
                  )}
                  <div className="card">
                    <div className="kv"><span>Delay</span><span>{cur.real != null ? `${cur.real} ms` : '—'}</span></div>
                    <div className="kv"><span>Ping</span><span>{cur.ping != null ? `${cur.ping} ms` : '—'}</span></div>
                    <div className="kv"><span>Result</span><span>{result(cur).t}</span></div>
                  </div>
                  <div className="card">
                    <div className="kv"><span>Protocol</span><span>{cur.protocol}</span></div>
                    <div className="kv"><span>Transport</span><span>{cur.transport}</span></div>
                    <div className="kv"><span>Security</span><span>{cur.security}</span></div>
                    <div className="kv"><span>SNI</span><span>{cur.sni}</span></div>
                    <div className="kv"><span>Group</span><span><Link2 size={14} style={{ verticalAlign: -2, marginRight: 4 }} />{cur.group}</span></div>
                  </div>
                  {on && live && (
                    <div className="l2" style={{ textAlign: 'center' }}>
                      Live: {live.name} · {live.real ?? '–'} ms
                    </div>
                  )}
                </motion.div>
              )}
            </AnimatePresence>
          </aside>
        </div>
      </main>
    </div>
  )
}
