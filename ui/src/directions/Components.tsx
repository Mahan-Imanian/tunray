// Dev-only comparison of three component directions for the critic round. Not shipped.
import { useState } from 'react'
import { motion } from 'motion/react'
import { ChevronDown, Globe, Laptop, Monitor, Play, Plug, Power, Server, ShieldCheck, Zap } from 'lucide-react'

type St = 'off' | 'connecting' | 'on'
const STATES: St[] = ['off', 'connecting', 'on']
const SERVER = { name: 'A-Samsung-PC', proto: 'REALITY · TCP', ms: 814 }

const CSS = `
.cx { min-height:100vh; background:#0c0c0d; color:#f2f2f7; font:13px/18px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif; padding:24px; }
.cx * { box-sizing:border-box; }
.cx h1 { font-size:20px; margin:0 0 4px; }
.cx .lead { color:#8e8e95; margin:0 0 20px; }
.cx .vrow { display:grid; grid-template-columns:repeat(3, 232px) minmax(0,1fr); gap:16px; margin-bottom:28px; align-items:start; }
.cx .vlabel { grid-column:1 / -1; display:flex; align-items:baseline; gap:10px; }
.cx .vlabel b { font-size:15px; }
.cx .vlabel span { color:#8e8e95; }
.cx .side { background:#161618; border-radius:12px; padding:10px; }
.cx .slab { color:#62666d; font-size:11px; margin:0 0 6px 2px; }
.cx .demo { display:flex; flex-direction:column; gap:16px; }
.cx button { font:inherit; color:inherit; }

/* ---------- A: Route (Linear calm, levels not boxes) ---------- */
.a .mod { padding:12px 10px 10px; }
.a .st { display:flex; align-items:center; gap:8px; font-weight:600; font-size:14px; }
.a .st i { width:8px; height:8px; border-radius:50%; background:#62666d; }
.a .st.on i { background:#32d74b; }
.a .st.connecting i { background:#4c9dff; }
.a .st time { margin-left:auto; font:500 12px "Cascadia Mono",Consolas,monospace; color:#8a8f98; }
.a .route { position:relative; margin:12px 0 12px 3px; padding-left:18px; display:flex; flex-direction:column; gap:10px; }
.a .route::before { content:""; position:absolute; left:3px; top:9px; bottom:9px; border-left:2px dashed #34343a; }
.a .route.on::before { border-left:2px solid #32d74b; }
.a .route.connecting::before { border-left:2px dashed #4c9dff; animation:a-flow .8s linear infinite; }
@keyframes a-flow { to { background-position:0 8px } }
.a .node { position:relative; display:flex; flex-direction:column; }
.a .node::before { content:""; position:absolute; left:-19px; top:5px; width:8px; height:8px; border-radius:50%; background:#161618; box-shadow:inset 0 0 0 2px #62666d; }
.a .route.on .node::before { box-shadow:inset 0 0 0 2px #32d74b; }
.a .node.srv::before { background:#62666d; }
.a .route.on .node.srv::before { background:#32d74b; }
.a .route.connecting .node.srv::before { background:#4c9dff; box-shadow:inset 0 0 0 2px #4c9dff; }
.a .node b { font-weight:500; }
.a .node small { color:#8a8f98; font-size:12px; }
.a .modes { display:grid; grid-template-columns:repeat(3,1fr); background:#0f0f10; border-radius:8px; padding:2px; position:relative; }
.a .modes button { position:relative; height:28px; border:0; background:none; color:#8a8f98; font-size:12px; font-weight:500; cursor:pointer; border-radius:6px; }
.a .modes button[aria-checked=true] { color:#f7f8f8; }
.a .modes .th { position:absolute; inset:0; border-radius:6px; background:#2a2a2e; box-shadow:0 1px 2px #0006, inset 0 0 0 1px #ffffff12; }
.a .modes .lab { position:relative; }
.a .hint { color:#8a8f98; font-size:12px; margin:6px 2px 0; }
.a .tabs { display:flex; gap:20px; border-bottom:1px solid #ffffff10; }
.a .tabs button { position:relative; border:0; background:none; padding:8px 0 10px; color:#8a8f98; font-weight:500; cursor:pointer; }
.a .tabs button[aria-selected=true] { color:#f7f8f8; }
.a .tabs .n { margin-left:6px; color:#62666d; font-variant-numeric:tabular-nums; }
.a .tabs .ul { position:absolute; left:0; right:0; bottom:-1px; height:2px; background:#4c9dff; border-radius:2px; }
.a .panel { padding:4px 2px; }
.a .panel h3 { font-size:12px; font-weight:500; color:#8a8f98; margin:0 0 10px; }
.a .nums { display:flex; gap:28px; }
.a .nums div b { display:block; font-size:24px; line-height:28px; font-weight:600; letter-spacing:-.4px; font-variant-numeric:tabular-nums; }
.a .nums div span { color:#8a8f98; font-size:12px; }
.a .rule { height:1px; background:#ffffff0d; margin:16px 0; }
.a .rows .r { display:flex; align-items:center; justify-content:space-between; min-height:44px; border-bottom:1px solid #ffffff0a; }
.a .rows .r:last-child { border-bottom:0; }
.a .rows small { display:block; color:#8a8f98; font-size:12px; }
.a .tog { width:34px; height:20px; border-radius:10px; background:#3a3a3e; position:relative; }
.a .tog::after { content:""; position:absolute; top:2px; left:2px; width:16px; height:16px; border-radius:50%; background:#f2f2f7; }
.a .tog.on { background:#0b63ce; } .a .tog.on::after { left:16px; }

/* ---------- B: Instrument (Raycast-for-Windows pro tool) ---------- */
.b .side { background:linear-gradient(#1e1e20,#19191b); box-shadow:inset 0 0 0 1px #ffffff12; border-radius:8px; }
.b .mod { border-radius:8px; background:#111113; box-shadow:inset 0 0 0 1px #ffffff14, inset 0 1px 0 #ffffff0a; overflow:hidden; }
.b .bar { display:flex; align-items:center; gap:8px; padding:8px 10px; border-bottom:1px solid #ffffff10; font-size:11px; color:#8e8e95; letter-spacing:.02em; }
.b .chip { display:inline-flex; align-items:center; gap:6px; height:20px; padding:0 8px; border-radius:4px; font-size:11px; font-weight:600; color:#c7c7cc; background:#ffffff10; }
.b .chip.on { background:#32d74b26; color:#5fe07a; } .b .chip.connecting { background:#4c9dff26; color:#8cc0ff; }
.b .bar time { margin-left:auto; font:500 11px "Cascadia Mono",Consolas,monospace; }
.b .tele { padding:8px 10px; display:grid; grid-template-columns:62px minmax(0,1fr); row-gap:6px; font-size:12px; }
.b .tele dt { color:#78787c; font:500 11px "Cascadia Mono",Consolas,monospace; padding-top:1px; }
.b .tele dd { margin:0; font-variant-numeric:tabular-nums; white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
.b .ticks { display:inline-flex; gap:2px; vertical-align:middle; margin-left:6px; }
.b .ticks i { width:3px; border-radius:1px; background:#4c9dff; opacity:.8; }
.b .split { display:flex; margin:2px 10px 10px; height:30px; }
.b .split button { border:0; cursor:pointer; background:#0b63ce; color:#fff; font-weight:600; font-size:12px; display:inline-flex; align-items:center; gap:6px; justify-content:center; }
.b .split .main { flex:1; border-radius:6px 0 0 6px; }
.b .split .more { width:auto; padding:0 8px; border-radius:0 6px 6px 0; margin-left:1px; background:#0a55b0; font-weight:500; }
.b .split.dis button { background:#2a2a2e; color:#f2f2f7; } .b .split.dis .more { background:#252528; }
.b kbd { font:11px "Segoe UI",system-ui; min-width:18px; height:18px; padding:0 4px; border-radius:4px; box-shadow:inset 0 0 0 1px #ffffff30; color:#ffffff99; display:inline-grid; place-items:center; }
.b .chips { display:flex; gap:4px; padding:3px; border-radius:6px; background:#111113; box-shadow:inset 0 0 0 1px #ffffff12; width:max-content; }
.b .chips button { height:26px; padding:0 8px; border:0; border-radius:4px; background:none; color:#8e8e95; display:inline-flex; align-items:center; gap:6px; font-weight:500; cursor:pointer; }
.b .chips button[aria-selected=true] { background:#4c9dff1f; color:#8cc0ff; box-shadow:inset 0 0 0 1px #4c9dff40; }
.b .chips .n { font-variant-numeric:tabular-nums; color:inherit; opacity:.7; }
.b .card { border-radius:8px; background:linear-gradient(#1f1f21,#1a1a1c); box-shadow:inset 0 0 0 1px #ffffff12, inset 0 1px 0 #ffffff0d, 0 8px 20px #0005; }
.b .card .ch { display:flex; align-items:center; gap:8px; height:34px; padding:0 12px; border-bottom:1px solid #ffffff0d; font-size:11px; color:#8e8e95; letter-spacing:.02em; }
.b .card .ch kbd { margin-left:auto; }
.b .card .cb { padding:12px; }
.b .meter { display:grid; grid-template-columns:repeat(24,1fr); gap:2px; height:22px; }
.b .meter i { border-radius:2px; }
.b .lg { display:flex; gap:14px; margin-top:10px; font-size:12px; color:#8e8e95; } .b .lg b { color:#f2f2f7; font-variant-numeric:tabular-nums; margin-left:4px; }
.b .rows .r { display:flex; align-items:center; justify-content:space-between; height:36px; padding:0 12px; border-top:1px solid #ffffff0a; }
.b .rows .r:first-child { border-top:0; }
.b .rows small { color:#78787c; font-size:11px; margin-left:8px; }
.b .tog { width:30px; height:16px; border-radius:4px; background:#3a3a3e; position:relative; }
.b .tog::after { content:""; position:absolute; top:2px; left:2px; width:12px; height:12px; border-radius:3px; background:#f2f2f7; }
.b .tog.on { background:#0b63ce; } .b .tog.on::after { left:16px; }

/* ---------- C: Layers (state as a stack of checks, mode as radio cards) ---------- */
.c .side { background:#151517; border-radius:14px; }
.c .mod { padding:12px; border-radius:12px; background:radial-gradient(120% 90% at 0% 0%, var(--tint) 0%, transparent 60%), #1b1b1e; box-shadow:0 1px 0 #ffffff0a inset, 0 10px 24px #0006; }
.c .mod.off { --tint:#ff69611f; } .c .mod.connecting { --tint:#4c9dff24; } .c .mod.on { --tint:#32d74b26; }
.c .big { font-size:18px; line-height:24px; font-weight:700; letter-spacing:-.2px; }
.c .sub { color:#a1a1a8; font-size:12px; }
.c .layers { list-style:none; margin:12px 0; padding:0; display:flex; flex-direction:column; gap:6px; }
.c .layers li { display:flex; align-items:center; gap:8px; font-size:12px; color:#a1a1a8; }
.c .layers li i { width:16px; height:16px; border-radius:5px; display:grid; place-items:center; background:#ffffff10; flex:none; }
.c .layers li.ok { color:#f2f2f7; } .c .layers li.ok i { background:#32d74b; color:#08240f; }
.c .layers li.busy i { background:#4c9dff; }
.c .cta { width:100%; height:36px; border-radius:10px; border:0; font-weight:600; display:flex; align-items:center; justify-content:center; gap:8px; cursor:pointer; }
.c .cta.go { background:#f2f2f7; color:#111; } .c .cta.stop { background:#ffffff14; color:#f2f2f7; }
.c .radios { display:flex; flex-direction:column; gap:6px; margin-top:10px; }
.c .radio { display:flex; gap:10px; align-items:flex-start; padding:8px 10px; border-radius:10px; background:#ffffff08; cursor:pointer; text-align:left; border:0; }
.c .radio[aria-checked=true] { background:#4c9dff1a; box-shadow:inset 0 0 0 1.5px #4c9dff; }
.c .radio svg { margin-top:1px; color:#a1a1a8; flex:none; }
.c .radio[aria-checked=true] svg { color:#8cc0ff; }
.c .radio b { display:block; font-weight:600; font-size:12px; } .c .radio small { color:#a1a1a8; font-size:11px; line-height:15px; }
.c .pills { display:flex; gap:6px; flex-wrap:wrap; }
.c .pills button { height:30px; padding:0 12px; border-radius:15px; border:0; background:#ffffff0d; color:#a1a1a8; font-weight:500; cursor:pointer; display:inline-flex; gap:6px; align-items:center; }
.c .pills button[aria-selected=true] { background:#f2f2f7; color:#111; }
.c .pills .n { opacity:.6; font-variant-numeric:tabular-nums; }
.c .tile { border-radius:14px; background:#1b1b1e; box-shadow:0 1px 0 #ffffff0a inset, 0 10px 24px #0005; padding:16px; position:relative; overflow:hidden; }
.c .tile::before { content:""; position:absolute; left:0; top:0; right:0; height:3px; background:linear-gradient(90deg,#32d74b,#ffc266 60%,#ff8a84); }
.c .tile h3 { margin:0 0 10px; font-size:13px; font-weight:600; }
.c .tnums { display:grid; grid-template-columns:repeat(4,1fr); gap:8px; }
.c .tnums b { display:block; font-size:22px; font-weight:700; font-variant-numeric:tabular-nums; }
.c .tnums span { color:#a1a1a8; font-size:11px; }
.c .rows { border-radius:14px; background:#1b1b1e; overflow:hidden; }
.c .rows .r { display:flex; align-items:center; justify-content:space-between; min-height:52px; padding:0 14px; }
.c .rows .r + .r { box-shadow:0 -1px 0 #ffffff0a; }
.c .rows small { display:block; color:#a1a1a8; font-size:12px; }
.c .tog { width:42px; height:24px; border-radius:12px; background:#3a3a3e; position:relative; }
.c .tog::after { content:""; position:absolute; top:3px; left:3px; width:18px; height:18px; border-radius:50%; background:#fff; box-shadow:0 1px 3px #0006; }
.c .tog.on { background:#32d74b; } .c .tog.on::after { left:21px; }
`

const TITLE: Record<St, string> = { off: 'Not protected', connecting: 'Connecting…', on: 'Protected' }

function A({ s }: { s: St }) {
  const [mode, setMode] = useState(s === 'off' ? 'off' : 'system')
  return (
    <div className="side">
      <div className="mod">
        <div className={`st ${s}`}>
          <i />
          {TITLE[s]}
          {s === 'on' && <time>02:14:09</time>}
        </div>
        <div className={`route ${s}`}>
          <div className="node">
            <b>This PC</b>
          </div>
          <div className="node srv">
            <b>{s === 'off' ? 'No server' : SERVER.name}</b>
            <small>{s === 'off' ? 'Selected: A-Samsung-PC' : s === 'connecting' ? 'Checking it answers…' : `${SERVER.proto} · ${SERVER.ms} ms`}</small>
          </div>
          <div className="node">
            <b>Internet</b>
            <small>{s === 'on' ? 'Exit via your server' : 'Directly from this PC'}</small>
          </div>
        </div>
        <div className="modes" role="radiogroup" aria-label="Mode">
          {[
            ['off', 'Off'],
            ['ports', 'App ports'],
            ['system', 'Whole PC'],
          ].map(([k, l]) => (
            <button key={k} role="radio" aria-checked={mode === k} onClick={() => setMode(k)}>
              {mode === k && <motion.span layoutId={`a-th-${s}`} className="th" transition={{ type: 'spring', visualDuration: 0.25, bounce: 0.1 }} />}
              <span className="lab">{l}</span>
            </button>
          ))}
        </div>
        <p className="hint">{mode === 'off' ? 'Pick App ports or Whole PC to connect.' : mode === 'ports' ? 'Only apps you point at it use it.' : 'Browsers and most apps use it.'}</p>
      </div>
    </div>
  )
}

function ADemo() {
  const [tab, setTab] = useState('all')
  return (
    <div className="demo">
      <div className="tabs" role="tablist">
        {[
          ['all', 'All', 5],
          ['ok', 'Working', 5],
          ['un', 'Not tested', 0],
          ['fail', 'Failed', 0],
        ].map(([k, l, n]) => (
          <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k as string)}>
            {l}
            <span className="n">{n}</span>
            {tab === k && <motion.span layoutId="a-ul" className="ul" transition={{ type: 'spring', visualDuration: 0.25, bounce: 0.1 }} />}
          </button>
        ))}
      </div>
      <div className="panel">
        <h3>Servers</h3>
        <div className="nums">
          <div>
            <b style={{ color: '#5fe07a' }}>3</b>
            <span>Work</span>
          </div>
          <div>
            <b style={{ color: '#ffc266' }}>2</b>
            <span>Slow</span>
          </div>
          <div>
            <b>0</b>
            <span>Failed</span>
          </div>
          <div>
            <b>814 ms</b>
            <span>Fastest, A-Samsung-PC</span>
          </div>
        </div>
        <div className="rule" />
        <h3>Testing</h3>
        <div className="rows">
          <div className="r">
            <span>
              Use as the Windows system proxy<small>Browsers and most apps follow it</small>
            </span>
            <span className="tog on" />
          </div>
          <div className="r">
            <span>
              Servers tested at once<small>Lower it if your network struggles</small>
            </span>
            <span style={{ fontVariantNumeric: 'tabular-nums' }}>16</span>
          </div>
        </div>
      </div>
    </div>
  )
}

function B({ s }: { s: St }) {
  const ticks = [9, 12, 8, 14, 11, 10, 13, 9, 12, 15, 10, 11]
  return (
    <div className="side">
      <div className="mod">
        <div className="bar">
          <span className={`chip ${s}`}>{s === 'on' ? <ShieldCheck size={12} /> : s === 'connecting' ? <Zap size={12} /> : <Power size={12} />}{TITLE[s]}</span>
          {s === 'on' && <time>02:14:09</time>}
        </div>
        <dl className="tele">
          <dt>server</dt>
          <dd>{SERVER.name}</dd>
          <dt>delay</dt>
          <dd>
            {s === 'on' ? `${SERVER.ms} ms` : s === 'connecting' ? 'checking…' : '—'}
            {s === 'on' && (
              <span className="ticks" aria-hidden>
                {ticks.map((h, i) => (
                  <i key={i} style={{ height: h }} />
                ))}
              </span>
            )}
          </dd>
          <dt>mode</dt>
          <dd>{s === 'off' ? 'off' : 'system proxy'}</dd>
        </dl>
        <div className={`split ${s === 'off' ? '' : 'dis'}`}>
          <button className="main">
            <Power size={13} /> {s === 'off' ? 'Connect' : s === 'connecting' ? 'Cancel' : 'Disconnect'}
          </button>
          <button className="more" aria-label="Mode">
            System <ChevronDown size={12} />
          </button>
        </div>
      </div>
    </div>
  )
}

function BDemo() {
  const [tab, setTab] = useState('all')
  const colors = ['#5fe07a', '#5fe07a', '#5fe07a', '#ffc266', '#ffc266']
  return (
    <div className="demo">
      <div className="chips" role="tablist">
        {[
          ['all', 'All', 5, '1'],
          ['ok', 'Working', 5, '2'],
          ['un', 'Not tested', 0, '3'],
          ['fail', 'Failed', 0, '4'],
        ].map(([k, l, n, key]) => (
          <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k as string)}>
            {l}
            <span className="n">{n}</span>
            <kbd>{key}</kbd>
          </button>
        ))}
      </div>
      <div className="card">
        <div className="ch">
          <Server size={12} /> SERVERS
          <kbd>T</kbd>
        </div>
        <div className="cb">
          <div className="meter">
            {Array.from({ length: 24 }, (_, i) => (
              <i key={i} style={{ background: colors[Math.floor((i / 24) * 5)] }} />
            ))}
          </div>
          <div className="lg">
            Work<b>3</b> Slow<b>2</b> Failed<b>0</b>
            <span style={{ marginLeft: 'auto' }}>
              Fastest<b>814 ms</b>
            </span>
          </div>
        </div>
      </div>
      <div className="card rows">
        <div className="r">
          <span>
            System proxy<small>browsers and most apps</small>
          </span>
          <span className="tog on" />
        </div>
        <div className="r">
          <span>
            Servers tested at once<small>lower on weak networks</small>
          </span>
          <span style={{ fontVariantNumeric: 'tabular-nums' }}>16</span>
        </div>
      </div>
    </div>
  )
}

function C({ s }: { s: St }) {
  const [mode, setMode] = useState('system')
  const layers: [string, 'ok' | 'busy' | ''][] = [
    ['Engine verified', 'ok'],
    [s === 'off' ? 'No server connected' : `Server answers (${s === 'on' ? `${SERVER.ms} ms` : 'checking'})`, s === 'on' ? 'ok' : s === 'connecting' ? 'busy' : ''],
    [mode === 'system' ? 'Windows uses it' : 'Apps you set up use it', s === 'on' ? 'ok' : ''],
  ]
  return (
    <div className="side">
      <div className={`mod ${s}`}>
        <div className="big">{TITLE[s]}</div>
        <div className="sub">{s === 'off' ? 'Traffic goes out directly' : SERVER.name}</div>
        <ul className="layers">
          {layers.map(([t, k]) => (
            <li key={t} className={k}>
              <i>{k === 'ok' ? '✓' : ''}</i>
              {t}
            </li>
          ))}
        </ul>
        <button className={`cta ${s === 'off' ? 'go' : 'stop'}`}>
          <Power size={15} /> {s === 'off' ? 'Connect' : s === 'connecting' ? 'Cancel' : 'Disconnect'}
        </button>
        <div className="radios" role="radiogroup">
          {[
            ['ports', 'App ports', 'Only apps you point at it', Plug],
            ['system', 'Whole PC', 'Browsers and most apps', Monitor],
          ].map(([k, l, d, I]) => {
            const Icon = I as typeof Plug
            return (
              <button key={k as string} className="radio" role="radio" aria-checked={mode === k} onClick={() => setMode(k as string)}>
                <Icon size={15} />
                <span>
                  <b>{l as string}</b>
                  <small>{d as string}</small>
                </span>
              </button>
            )
          })}
        </div>
      </div>
    </div>
  )
}

function CDemo() {
  const [tab, setTab] = useState('all')
  return (
    <div className="demo">
      <div className="pills" role="tablist">
        {[
          ['all', 'All', 5],
          ['ok', 'Working', 5],
          ['un', 'Not tested', 0],
          ['fail', 'Failed', 0],
        ].map(([k, l, n]) => (
          <button key={k} role="tab" aria-selected={tab === k} onClick={() => setTab(k as string)}>
            {l}
            <span className="n">{n}</span>
          </button>
        ))}
      </div>
      <div className="tile">
        <h3>Servers</h3>
        <div className="tnums">
          <div>
            <b>3</b>
            <span>Work</span>
          </div>
          <div>
            <b>2</b>
            <span>Slow</span>
          </div>
          <div>
            <b>0</b>
            <span>Failed</span>
          </div>
          <div>
            <b>814</b>
            <span>ms fastest</span>
          </div>
        </div>
      </div>
      <div className="rows">
        <div className="r">
          <span>
            Use as the Windows system proxy<small>Browsers and most apps follow it</small>
          </span>
          <span className="tog on" />
        </div>
        <div className="r">
          <span>
            Servers tested at once<small>Lower it if your network struggles</small>
          </span>
          <span>16</span>
        </div>
      </div>
    </div>
  )
}

export default function Components() {
  return (
    <div className="cx">
      <style>{CSS}</style>
      <h1>Component directions</h1>
      <p className="lead">Connection module in three states, then a selector, a summary panel and a settings group. Same copy and data in each.</p>
      {[
        ['A · Route', 'Linear-calm: levels and hairlines instead of boxes; the connection drawn as a path; one mode control replaces two switches', 'a', A, ADemo],
        ['B · Instrument', 'Raycast-for-Windows pro tool: opaque panels with inner highlight, telemetry readout, split button, key hints', 'b', B, BDemo],
        ['C · Layers', 'Consumer-bold: state as a stack of passed checks, tinted by state, mode as radio cards, elevated tiles', 'c', C, CDemo],
      ].map(([name, note, cls, Mod, Demo]) => {
        const M = Mod as typeof A
        const D = Demo as typeof ADemo
        return (
          <section key={cls as string} className={`vrow ${cls as string}`}>
            <div className="vlabel">
              <b>{name as string}</b>
              <span>{note as string}</span>
            </div>
            {STATES.map((s) => (
              <div key={s}>
                <p className="slab">{s}</p>
                <M s={s} />
              </div>
            ))}
            <div>
              <p className="slab">selector · panel · settings</p>
              <D />
            </div>
          </section>
        )
      })}
      <p className="lead" style={{ marginTop: 8 }}>
        <Globe size={12} /> <Laptop size={12} /> <Play size={12} /> icons from lucide, as in the app.
      </p>
    </div>
  )
}
