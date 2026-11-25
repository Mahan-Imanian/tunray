import { useMemo, useState } from 'react'
import { ArrowDown, ArrowUp, Info, Plus, Search, Trash2 } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import type { Rule, RuleAction } from '../types'
import { useSettings } from './useSettings'
import { ACTION_LABEL, describeMatcher, matches, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'

const ACTIONS: RuleAction[] = ['direct', 'proxy', 'block']

export default function Rules({ ctx }: { ctx: PageCtx }) {
  const { settings, save, saving } = useSettings(ctx)
  const [draft, setDraft] = useState('')
  const [action, setAction] = useState<RuleAction>('direct')
  const [probe, setProbe] = useState('')
  const rules = useMemo(() => settings?.routing.rules ?? [], [settings])
  const mode = settings?.routing.mode ?? 'rules'
  const userRules = rules.filter((r) => !r.preset)
  const presets = useMemo(() => settings?.presets ?? [], [settings])

  const setRules = (next: Rule[], msg?: string) => settings && save({ ...settings, routing: { ...settings.routing, rules: next } }, msg)

  const add = async () => {
    const text = draft.trim()
    if (!text) return
    if (await setRules([...rules, { id: '', match: text, action, enabled: true }], ctx.snap?.conn.phase === 'on' ? 'Rule added and applied' : 'Rule added')) setDraft('')
  }

  const move = (r: Rule, dir: -1 | 1) => {
    const i = rules.indexOf(r)
    const j = i + dir
    if (j < 0 || j >= rules.length) return
    const next = [...rules]
    ;[next[i], next[j]] = [next[j], next[i]]
    void setRules(next)
  }

  const presetOn = (id: string) => rules.some((r) => r.preset === id && r.enabled)
  const togglePreset = (id: string, on: boolean) => {
    const p = presets.find((x) => x.id === id)
    if (!p) return
    const rest = rules.filter((r) => r.preset !== id)
    void setRules(on ? [...rest, ...p.matchers.map((m) => ({ id: '', match: m, action: p.action, enabled: true, preset: id }))] : rest, on ? `${p.name}: on` : `${p.name}: off`)
  }

  const verdict = useMemo(() => {
    const host = probe
      .trim()
      .replace(/^https?:\/\//, '')
      .split(/[/?#]/)[0]
    if (!host) return null
    if (/^(10\.|192\.168\.|127\.|169\.254\.)/.test(host) || /^172\.(1[6-9]|2\d|3[01])\./.test(host) || host === 'localhost') return { route: 'direct', why: 'Private and local addresses always go direct.' }
    if (mode === 'global') return { route: 'proxy', why: 'Global mode sends everything through the proxy.' }
    const hit = rules.find((r) => r.enabled && matches(r.match, host))
    if (hit) {
      const preset = presets.find((p) => p.id === hit.preset)
      return { route: hit.action, why: preset ? `Matched by the preset “${preset.name}”.` : `Matched by your rule for ${describeMatcher(hit.match).main}.` }
    }
    return { route: 'proxy', why: 'No rule matches, so it goes through the proxy.' }
  }, [probe, rules, mode, presets])

  return (
    <div className="pg">
      <PageHead title="Rules" sub={mode === 'global' ? 'Everything goes through the proxy' : `${rules.filter((r) => r.enabled).length} active · first match wins · anything else goes through the proxy`}>
        <div className="seg" role="radiogroup" aria-label="Routing mode">
          {(['rules', 'global'] as const).map((m) => (
            <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? 'on' : ''} disabled={!settings || saving} onClick={() => settings && mode !== m && save({ ...settings, routing: { ...settings.routing, mode: m } }, m === 'global' ? 'Everything now goes through the proxy' : 'Rules are on')}>
              {mode === m && <span className="thumb static" />}
              <span className="lab">{m === 'rules' ? 'Use rules' : 'Global'}</span>
            </button>
          ))}
        </div>
      </PageHead>

      <div className="stack">
        <form
          className="card addrule"
          onSubmit={(e) => {
            e.preventDefault()
            void add()
          }}
        >
          <label className="field grow">
            <span className="sr-only">Site or address</span>
            <input value={draft} onChange={(e) => setDraft(e.target.value)} placeholder="Site or address: example.com, *.example.org, 10.0.0.0/8" disabled={!settings} />
          </label>
          <div className="seg small" role="radiogroup" aria-label="What to do">
            {ACTIONS.map((a) => (
              <button type="button" key={a} role="radio" aria-checked={action === a} className={action === a ? 'on' : ''} onClick={() => setAction(a)}>
                {action === a && <span className="thumb static" />}
                <span className="lab">{ACTION_LABEL[a]}</span>
              </button>
            ))}
          </div>
          <button className="btn primary" type="submit" disabled={!draft.trim() || saving || !settings}>
            <Plus size={15} aria-hidden />
            Add rule
          </button>
        </form>

        <section className="card" aria-label="Your rules">
          <div className="card-h">
            <h2>Your rules</h2>
            <span className="card-note">Checked top to bottom. Use the arrows to change the order.</span>
          </div>
          {userRules.length === 0 ? (
            <div className="card-empty">
              No rules yet. Add one above, or open <button className="btn link inline" onClick={() => ctx.go('activity')}>Activity</button> and pick a site your apps already use.
            </div>
          ) : (
            <ol className="rules">
              {userRules.map((r) => {
                const d = describeMatcher(r.match)
                const i = rules.indexOf(r)
                return (
                  <li key={r.id} className={r.enabled ? '' : 'off'}>
                    <span className="rn">{i + 1}</span>
                    <span className="rm">
                      <b>{d.main}</b>
                      <small>{d.sub}</small>
                    </span>
                    <RoutePill route={r.action} />
                    <span className="ra">
                      <button className="icon-btn" aria-label={`Move ${d.main} up`} disabled={i === 0 || saving} onClick={() => move(r, -1)}>
                        <ArrowUp size={14} />
                      </button>
                      <button className="icon-btn" aria-label={`Move ${d.main} down`} disabled={i === rules.length - 1 || saving} onClick={() => move(r, 1)}>
                        <ArrowDown size={14} />
                      </button>
                      <Switch checked={r.enabled} disabled={saving} onCheckedChange={(v) => void setRules(rules.map((x) => (x === r ? { ...x, enabled: v } : x)))} aria-label={`Use the rule for ${d.main}`} className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]" />
                      <button className="icon-btn danger" aria-label={`Delete the rule for ${d.main}`} disabled={saving} onClick={() => void setRules(rules.filter((x) => x !== r), `Removed ${d.main}`)}>
                        <Trash2 size={14} />
                      </button>
                    </span>
                  </li>
                )
              })}
            </ol>
          )}
        </section>

        <section className="card" aria-label="Presets">
          <div className="card-h">
            <h2>Presets</h2>
            <span className="card-note">Built in, no downloads</span>
          </div>
          <div className="grp">
            {presets.map((p) => (
              <label className="preset" key={p.id}>
                <span>
                  <b>{p.name}</b>
                  <small>{p.description}</small>
                </span>
                <Switch checked={presetOn(p.id)} disabled={saving || !settings} onCheckedChange={(v) => togglePreset(p.id, v)} aria-label={p.name} className="data-checked:bg-[#0b63ce] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]" />
              </label>
            ))}
          </div>
          <p className="card-note" style={{ marginTop: 10, display: 'flex', gap: 6 }}>
            <Info size={14} style={{ flex: 'none', marginTop: 2 }} aria-hidden />
            Private networks (your router, 192.168.x.x, 10.x.x.x) always go direct, whatever the rules say.
          </p>
        </section>

        <section className="card" aria-label="Check a site">
          <div className="card-h">
            <h2>Where would a site go?</h2>
          </div>
          <label className="field">
            <Search size={15} aria-hidden />
            <input value={probe} onChange={(e) => setProbe(e.target.value)} placeholder="Type a site, for example shaparak.ir" aria-label="Site to check" />
          </label>
          {verdict && (
            <div className="verdict" aria-live="polite">
              <RoutePill route={verdict.route} />
              <span>{verdict.why}</span>
            </div>
          )}
        </section>
      </div>
    </div>
  )
}
