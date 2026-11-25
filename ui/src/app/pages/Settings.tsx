import { useState } from 'react'
import { Minus, Plus } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { type PageCtx } from './common'
import { PageHead } from './ui'
import { useSettings } from './useSettings'

const SHORTCUTS: [string, string][] = [
  ['Ctrl 1…6', 'Go to Overview, Servers, Rules, Activity, Logs, Settings'],
  ['Ctrl F', 'Search the current list'],
  ['Ctrl V', 'Add servers from the clipboard (outside text fields)'],
  ['↑ ↓ Home End', 'Move through the server list'],
  ['Enter', 'Connect to the selected server'],
  ['Ctrl Enter', 'Add what you pasted in the Add servers dialog'],
  ['Esc', 'Clear a search box or close a dialog'],
]

function Stepper({ value, min, max, ladder, unit, label, onChange, disabled }: { value: number; min: number; max: number; ladder?: number[]; unit?: string; label: string; onChange: (v: number) => void; disabled?: boolean }) {
  const set = (v: number) => onChange(Math.min(max, Math.max(min, v)))
  const down = () => (ladder ? [...ladder].reverse().find((x) => x < value) ?? min : value - 1)
  const up = () => (ladder ? ladder.find((x) => x > value) ?? max : value + 1)
  return (
    <span className="stepper" role="group" aria-label={label}>
      <button className="icon-btn" aria-label={`Less ${label.toLowerCase()}`} disabled={disabled || value <= min} onClick={() => set(down())}>
        <Minus size={13} />
      </button>
      <output aria-live="polite">
        {value}
        {unit && <small> {unit}</small>}
      </output>
      <button className="icon-btn" aria-label={`More ${label.toLowerCase()}`} disabled={disabled || value >= max} onClick={() => set(up())}>
        <Plus size={13} />
      </button>
    </span>
  )
}

export default function Settings({ ctx }: { ctx: PageCtx }) {
  const { settings, save, saving } = useSettings(ctx)
  const [draft, setProbe] = useState<string | null>(null)
  const probe = draft ?? settings?.probe_url ?? ''
  const sysProxy = ctx.snap?.conn.system_proxy ?? false
  const core = ctx.snap?.core
  const disabled = !settings || saving || ctx.engineDown

  return (
    <div className="pg">
      <PageHead title="Settings" sub="Changes save as you make them" />
      <div className="stack narrow">
        <section aria-labelledby="set-conn">
          <h2 className="gh" id="set-conn">
            Connection
          </h2>
          <div className="grp">
            <label className="preset">
              <span>
                <b>Use as the Windows system proxy</b>
                <small>Browsers and most apps follow it. Your previous proxy setting comes back when you disconnect, even after a crash.</small>
              </span>
              <Switch checked={sysProxy} disabled={ctx.engineDown} onCheckedChange={(v) => void ctx.call({ type: 'set_system_proxy', enabled: v }).catch(() => {})} aria-label="Use as the Windows system proxy" className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]" />
            </label>
            <div className="preset">
              <span>
                <b>VPN mode</b>
                <small>Sends every app through the tunnel. Not available yet: it is being tested, and it won't start alongside another VPN.</small>
              </span>
              <span className="pill" style={{ background: 'rgba(255,255,255,.08)', color: '#a1a1a8' }}>
                Coming
              </span>
            </div>
          </div>
        </section>

        <section aria-labelledby="set-test">
          <h2 className="gh" id="set-test">
            Testing
          </h2>
          <div className="grp">
            <div className="preset">
              <span>
                <b>Servers tested at once</b>
                <small>Lower it if your network struggles during a big test.</small>
              </span>
              <Stepper label="Servers at once" value={settings?.test_concurrency ?? 16} min={1} max={64} ladder={[1, 2, 4, 8, 12, 16, 24, 32, 48, 64]} disabled={disabled} onChange={(v) => settings && save({ ...settings, test_concurrency: v })} />
            </div>
            <div className="preset">
              <span>
                <b>Give up after</b>
                <small>How long a server has to answer before it counts as failed.</small>
              </span>
              <Stepper label="Timeout" unit="s" value={settings?.test_timeout_secs ?? 6} min={2} max={30} disabled={disabled} onChange={(v) => settings && save({ ...settings, test_timeout_secs: v })} />
            </div>
            <form
              className="preset"
              onSubmit={(e) => {
                e.preventDefault()
                if (settings && probe !== settings.probe_url) void save({ ...settings, probe_url: probe.trim() }, 'Test address saved').then((ok) => ok && setProbe(null))
              }}
            >
              <span>
                <b>Test address</b>
                <small>A tiny page fetched through each server. Change it if it's blocked where you are.</small>
              </span>
              <span className="field compact">
                <input value={probe} onChange={(e) => setProbe(e.target.value)} onBlur={(e) => e.currentTarget.form?.requestSubmit()} aria-label="Test address" disabled={disabled} spellCheck={false} />
              </span>
            </form>
          </div>
        </section>

        <section aria-labelledby="set-engine">
          <h2 className="gh" id="set-engine">
            Engine
          </h2>
          <div className="grp">
            <div className="kv">
              <span>Core</span>
              <span>{core ? `Xray ${core.version}` : '—'}</span>
            </div>
            <div className="kv">
              <span>Integrity</span>
              <span style={{ color: core?.verified ? '#5fe07a' : '#ff8a84' }}>{core ? (core.verified ? 'Matches the pinned hash' : 'Failed the check') : '—'}</span>
            </div>
            <div className="kv">
              <span>Closing the window</span>
              <span>Keeps the app in the tray</span>
            </div>
          </div>
        </section>

        <section aria-labelledby="set-privacy">
          <h2 className="gh" id="set-privacy">
            Privacy
          </h2>
          <div className="grp prose">
            <p>Your servers, rules and activity stay on this computer. The app makes no background calls of its own, except one small reachability check through your server every 30 seconds while you're connected. There are no IP-lookup services, analytics or update checks.</p>
          </div>
        </section>

        <section aria-labelledby="set-keys">
          <h2 className="gh" id="set-keys">
            Keyboard
          </h2>
          <div className="grp">
            {SHORTCUTS.map(([k, v]) => (
              <div className="kv keys" key={k}>
                <span>
                  {k.split(' ').map((x, i) => (
                    <kbd key={i}>{x}</kbd>
                  ))}
                </span>
                <span>{v}</span>
              </div>
            ))}
          </div>
        </section>

        <section aria-labelledby="set-about">
          <h2 className="gh" id="set-about">
            About
          </h2>
          <div className="grp">
            <div className="kv">
              <span>Version</span>
              <span>0.1.0</span>
            </div>
            <div className="kv">
              <span>Licence</span>
              <span>Not chosen yet</span>
            </div>
          </div>
        </section>
      </div>
    </div>
  )
}
