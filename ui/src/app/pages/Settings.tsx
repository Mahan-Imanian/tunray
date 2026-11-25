import { useEffect, useRef, useState, type ReactNode } from 'react'
import { toast } from 'sonner'
import { revealReport } from '../backend'
import { Check, Cpu, FileDown, Gauge, Info, Keyboard, LifeBuoy, Lock, Monitor, Plug, ShieldCheck, Waypoints, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { StateGlyph } from '../controls'
import { MODE_LABEL, type PageCtx } from './common'
import { PageHead } from './ui'
import { useSettings } from './useSettings'

const SECTIONS = [
  { id: 'connection', label: 'Connection', icon: Waypoints },
  { id: 'testing', label: 'Testing', icon: Gauge },
  { id: 'engine', label: 'Engine', icon: Cpu },
  { id: 'privacy', label: 'Privacy', icon: Lock },
  { id: 'keyboard', label: 'Keyboard', icon: Keyboard },
  { id: 'help', label: 'Help', icon: LifeBuoy },
  { id: 'about', label: 'About', icon: Info },
] as const

const SHORTCUTS: [string[], string][] = [
  [['Ctrl', 'K'], 'Search or run any command'],
  [['Ctrl', '1…6'], 'Switch pages'],
  [['Ctrl', 'F'], 'Search the list'],
  [['Ctrl', 'V'], 'Add servers from the clipboard'],
  [['↑', '↓'], 'Move through servers'],
  [['Enter'], 'Connect to the selected server'],
  [['Ctrl', 'Enter'], 'Add what you pasted'],
  [['Esc'], 'Clear a search or close a dialog'],
]

const CONCURRENCY = [1, 2, 4, 8, 12, 16, 24, 32, 48, 64]
const DEFAULT_PROBE = 'https://www.gstatic.com/generate_204'
/** Well-known tiny pages that answer with an empty 204/200; if one is blocked, another usually isn't. */
const PROBES = [
  { id: 'google', name: 'Google', host: 'gstatic.com', url: DEFAULT_PROBE },
  { id: 'cloudflare', name: 'Cloudflare', host: 'cp.cloudflare.com', url: 'https://cp.cloudflare.com/generate_204' },
  { id: 'microsoft', name: 'Microsoft', host: 'msftconnecttest.com', url: 'http://www.msftconnecttest.com/connecttest.txt' },
]

function Section({ id, title, desc, children }: { id: string; title: string; desc: string; children: ReactNode }) {
  return (
    <section className="set-sec" id={`set-${id}`} aria-labelledby={`set-${id}-h`} data-sec={id}>
      <header>
        <h2 id={`set-${id}-h`}>{title}</h2>
        <p>{desc}</p>
      </header>
      {children}
    </section>
  )
}

function Slider({ label, value, min, max, display, onCommit, disabled }: { label: string; value: number; min: number; max: number; display: (v: number) => string; onCommit: (v: number) => void; disabled?: boolean }) {
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
  const pct = ((v - min) / (max - min)) * 100
  const commit = () => {
    if (draft != null && draft !== value) onCommit(draft)
    setDraft(null)
  }
  return (
    <span className="slider">
      <input
        type="range"
        min={min}
        max={max}
        step={1}
        value={v}
        disabled={disabled}
        aria-label={label}
        aria-valuetext={display(v)}
        style={{ ['--pct' as string]: `${pct}%` }}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
      <output>{display(v)}</output>
    </span>
  )
}

export default function Settings({ ctx }: { ctx: PageCtx }) {
  const { settings, save, saving } = useSettings(ctx)
  const [draft, setProbe] = useState<string | null>(null)
  const probe = draft ?? settings?.probe_url ?? ''
  const [active, setActive] = useState<string>('connection')
  const [savingReport, setSavingReport] = useState(false)
  const scroller = useRef<HTMLDivElement>(null)
  const sysProxy = ctx.snap?.conn.system_proxy ?? false
  const core = ctx.snap?.core
  const disabled = !settings || saving || ctx.engineDown

  // Highlight the section in view, like a table of contents.
  useEffect(() => {
    const root = scroller.current
    if (!root) return
    const io = new IntersectionObserver(
      (entries) => {
        const top = entries.filter((e) => e.isIntersecting).sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)[0]
        if (top) setActive((top.target as HTMLElement).dataset.sec ?? 'connection')
      },
      { root, rootMargin: '0px 0px -60% 0px' },
    )
    root.querySelectorAll('[data-sec]').forEach((el) => io.observe(el))
    return () => io.disconnect()
  }, [])

  const go = (id: string) => {
    setActive(id)
    scroller.current?.querySelector(`#set-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }

  const setMode = (system: boolean) => void ctx.call({ type: 'set_system_proxy', enabled: system }).catch(() => {})

  return (
    <div className="pg flat set">
      <PageHead title="Settings" sub="Changes save as you make them" />
      <div className="set-body">
        <nav className="set-nav" aria-label="Settings sections">
          {SECTIONS.map(({ id, label, icon: Icon }) => (
            <button key={id} aria-current={active === id ? 'true' : undefined} onClick={() => go(id)}>
              <Icon size={15} aria-hidden />
              {label}
            </button>
          ))}
        </nav>
        <div className="set-scroll" ref={scroller}>
          <div className="set-col">
            <Section id="connection" title="Connection" desc="Who uses the connection once you connect. You can also switch this in the sidebar.">
              <div className="tiles" role="radiogroup" aria-label="Who uses the connection">
                <button className="tile" role="radio" aria-checked={!sysProxy} disabled={ctx.engineDown} onClick={() => sysProxy && setMode(false)}>
                  <span className="tile-ic">
                    <Plug size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.ports}</b>
                  <small>Only apps you point at the local ports. Windows settings stay as they are.</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <button className="tile" role="radio" aria-checked={sysProxy} disabled={ctx.engineDown} onClick={() => !sysProxy && setMode(true)}>
                  <span className="tile-ic">
                    <Monitor size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.system}</b>
                  <small>Sets the Windows proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <div className="tile soon" aria-disabled="true">
                  <span className="tile-ic">
                    <ShieldCheck size={18} aria-hidden />
                  </span>
                  <b>
                    VPN mode <span className="soon-tag">Not yet</span>
                  </b>
                  <small>Every app, through a virtual adapter. Still being tested, and it won't start while another VPN is on.</small>
                </div>
              </div>
              <div className="srows" style={{ marginTop: 12 }}>
                <label className="srow">
                  <span>
                    <b>Recover on its own</b>
                    <small>If your server stops answering, after sleep or a network change, reconnect it, then switch to the fastest working server. The connection stays up until a replacement answers.</small>
                  </span>
                  <Switch checked={settings?.auto_switch ?? true} disabled={disabled} onCheckedChange={(v) => settings && save({ ...settings, auto_switch: v }, v ? 'Automatic recovery is on' : 'Automatic recovery is off: the app only reconnects the same server')} aria-label="Recover on its own" className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]" />
                </label>
              </div>
            </Section>

            <Section id="testing" title="Testing" desc="How real-delay tests run through each server.">
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>Servers at once</b>
                    <small>Lower it if your network struggles during a big test.</small>
                  </span>
                  <Slider label="Servers tested at once" min={0} max={CONCURRENCY.length - 1} value={Math.max(0, CONCURRENCY.findIndex((c) => c >= (settings?.test_concurrency ?? 16)))} display={(i) => String(CONCURRENCY[i])} disabled={disabled} onCommit={(i) => settings && save({ ...settings, test_concurrency: CONCURRENCY[i] })} />
                </div>
                <div className="srow">
                  <span>
                    <b>Give up after</b>
                    <small>How long a server has to answer before it counts as failed.</small>
                  </span>
                  <Slider label="Timeout" min={2} max={30} value={settings?.test_timeout_secs ?? 6} display={(v) => `${v} s`} disabled={disabled} onCommit={(v) => settings && save({ ...settings, test_timeout_secs: v })} />
                </div>
                <div className="srow col">
                  <span>
                    <b>Test address</b>
                    <small>A tiny page fetched through each server to see if it answers. If one is blocked where you are, pick another.</small>
                  </span>
                  <div className="probes" role="radiogroup" aria-label="Test address">
                    {PROBES.map((pr) => {
                      const on = settings?.probe_url === pr.url
                      return (
                        <button key={pr.id} className="probe-opt" role="radio" aria-checked={on} disabled={disabled} onClick={() => settings && !on && save({ ...settings, probe_url: pr.url }, `Testing through ${pr.name}`).then((ok) => ok && setProbe(null))}>
                          <b>{pr.name}</b>
                          <small>{pr.host}</small>
                        </button>
                      )
                    })}
                    <button className="probe-opt" role="radio" aria-checked={!!settings && !PROBES.some((pr) => pr.url === settings.probe_url) || draft != null} disabled={disabled} onClick={() => setProbe(probe || 'https://')}>
                      <b>Custom</b>
                      <small>{settings && !PROBES.some((pr) => pr.url === settings.probe_url) ? new URL(settings.probe_url).host : 'your own address'}</small>
                    </button>
                  </div>
                  {(draft != null || (settings && !PROBES.some((pr) => pr.url === settings.probe_url))) && (
                    <form
                      className="probe-custom"
                      onSubmit={(e) => {
                        e.preventDefault()
                        if (settings && probe.trim() !== settings.probe_url) void save({ ...settings, probe_url: probe.trim() }, 'Test address saved').then((ok) => ok && setProbe(null))
                      }}
                    >
                      <span className="field grow">
                        <input value={probe} onChange={(e) => setProbe(e.target.value)} aria-label="Custom test address" placeholder="https://example.com/generate_204" disabled={disabled} spellCheck={false} autoFocus={draft != null} />
                      </span>
                      <button className="btn primary" type="submit" disabled={disabled || !probe.trim() || probe.trim() === settings?.probe_url}>
                        Save
                      </button>
                    </form>
                  )}
                </div>
              </div>
            </Section>

            <Section id="engine" title="Engine" desc="The core that carries your traffic, checked before every start.">
              <div className="engine">
                <StateGlyph state={core?.verified ? 'on' : 'off'} size={16} />
                <span>
                  <b>{core ? `Xray ${core.version}` : 'Engine not reached'}</b>
                  <small>{core ? (core.verified ? 'Matches the pinned SHA-256 hash' : `Failed the integrity check${core.error ? `: ${core.error}` : ''}`) : 'Starting…'}</small>
                </span>
              </div>
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>Closing the window</b>
                    <small>Keeps the app in the tray, so the connection stays up. Quit from the tray menu to disconnect.</small>
                  </span>
                </div>
              </div>
            </Section>

            <Section id="privacy" title="Privacy" desc="What the app does on its own, in plain words.">
              <ul className="checks">
                <li>
                  <Check size={14} aria-hidden />
                  Your servers, rules and activity stay on this computer.
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  One small reachability check through your server every 30 seconds, only while connected.
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  Copied logs hide IP addresses unless you turn that off.
                </li>
                <li className="no">
                  <X size={14} aria-hidden />
                  No IP-lookup services, no analytics, no update checks.
                </li>
              </ul>
            </Section>

            <Section id="keyboard" title="Keyboard" desc="Everything you can do with the mouse also works from the keyboard.">
              <dl className="keys">
                {SHORTCUTS.map(([keys, what]) => (
                  <div key={what}>
                    <dt>
                      {keys.map((k) => (
                        <kbd key={k}>{k}</kbd>
                      ))}
                    </dt>
                    <dd>{what}</dd>
                  </div>
                ))}
              </dl>
            </Section>

            <Section id="help" title="Help" desc="When something goes wrong, a report helps whoever you ask to look at it.">
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>Diagnostics report</b>
                    <small>Versions, mode, the shape of each server and the recent log, saved to your Downloads folder. Server names, addresses, hostnames, IDs and IP addresses are removed, so it is safe to share.</small>
                  </span>
                  <button
                    className="btn ghost"
                    disabled={ctx.engineDown || savingReport}
                    onClick={async () => {
                      setSavingReport(true)
                      try {
                        const r = await ctx.call<{ path: string }>({ type: 'save_diagnostics' })
                        toast.success('Diagnostics saved', { description: r.path.split(/[\\/]/).pop(), action: { label: 'Show in folder', onClick: () => revealReport(r.path) } })
                      } catch {
                        // the call already showed why
                      } finally {
                        setSavingReport(false)
                      }
                    }}
                  >
                    <FileDown size={14} aria-hidden />
                    {savingReport ? 'Saving…' : 'Save report'}
                  </button>
                </div>
              </div>
            </Section>

            <Section id="about" title="About" desc="vpn-app is a working name.">
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>Version</b>
                  </span>
                  <span className="mono">0.1.0</span>
                </div>
                <div className="srow">
                  <span>
                    <b>Licence</b>
                  </span>
                  <span className="muted">Not chosen yet</span>
                </div>
              </div>
            </Section>
          </div>
        </div>
      </div>
    </div>
  )
}
