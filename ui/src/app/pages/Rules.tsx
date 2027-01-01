// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import { Reorder, useDragControls } from 'motion/react'
import { AppWindow, Ban, Check, ChevronDown, CornerDownLeft, FolderOpen, Globe, GripVertical, Info, Search, SearchX, ShieldCheck, Trash2, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import type { Rule, RuleAction, RunningApp } from '../types'
import { useSettings } from './useSettings'
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import { Choice, Segments } from '../controls'
import { useReduceMotion } from '../motion'
import { activeRules, alwaysDirect, hostOf, matches } from '../match'
import { ACTION_LABEL, describeMatcher, modeOf, type PageCtx } from './common'
import { PageHead, RoutePill } from './ui'
import { t } from '../i18n'
import { SYSTEM } from '../system'
import { useDark } from '../theme'

const ACTIONS: { value: RuleAction; label: string; Icon: typeof Globe; what: () => string }[] = [
  { value: 'direct', get label() { return ACTION_LABEL.direct }, Icon: Globe, what: () => t('Over your own internet') },
  { value: 'proxy', get label() { return ACTION_LABEL.proxy }, Icon: ShieldCheck, what: () => t('Over your server') },
  { value: 'block', get label() { return ACTION_LABEL.block }, Icon: Ban, what: () => t("Can't connect at all") },
]

const squash = (s: string) => s.toLowerCase().replace(/\.exe$/, '').replace(/[^\p{L}\p{N}]/gu, '')

/** Keeps both ends of a long path, which say the most. */
const middle = (s: string, max = 34) => (s.length <= max ? s : `${s.slice(0, Math.ceil((max - 1) / 2))}…${s.slice(s.length - Math.floor((max - 1) / 2))}`)

/** The exe name when the headline doesn't already say it, otherwise the folder the app runs from. */
const appDetail = (a: RunningApp) => {
  if (squash(a.name) !== squash(a.exe) || !a.path) return a.exe
  const cut = Math.max(a.path.lastIndexOf('\\'), a.path.lastIndexOf('/'))
  return middle(cut > 0 ? a.path.slice(0, cut) : a.path)
}

function Highlight({ text, q }: { text: string; q: string }) {
  const i = q ? text.toLowerCase().indexOf(q.toLowerCase()) : -1
  if (i < 0) return <>{text}</>
  return (
    <>
      {text.slice(0, i)}
      <mark>{text.slice(i, i + q.length)}</mark>
      {text.slice(i + q.length)}
    </>
  )
}

/** Running apps to pick from, or any program on disk. Names are kept exactly, since the engine matches them as written. */
function AppPicker({ ctx, onPick, disabled }: { ctx: PageCtx; onPick: (name: string) => void; disabled: boolean }) {
  const dark = useDark()
  const [open, setOpen] = useState(false)
  const [apps, setApps] = useState<RunningApp[] | null>(null)
  const [q, setQ] = useState('')
  const [active, setActive] = useState(0)
  const file = useRef<HTMLInputElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const id = useId()
  const load = async () => setApps(await ctx.call<RunningApp[]>({ type: 'list_apps' }, { quiet: true }).catch(() => []))
  const needle = q.trim().toLowerCase()
  const shown = (apps ?? []).filter((a) => [a.name, a.exe, a.path].some((s) => s.toLowerCase().includes(needle)))
  const cur = Math.min(active, shown.length - 1)
  const optId = (i: number) => `${id}-o${i}`

  // Only keyboard moves scroll the list. A hover also moves the highlight, and scrolling then would drag the list under the pointer.
  const reveal = (i: number) => {
    const ul = list.current
    const el = ul?.children[i]
    if (!ul || !el) return
    const box = ul.getBoundingClientRect()
    const row = el.getBoundingClientRect()
    if (row.top < box.top) ul.scrollTop += row.top - box.top
    else if (row.bottom > box.bottom) ul.scrollTop += row.bottom - box.bottom
  }

  const pick = (name: string) => {
    onPick(name)
    setOpen(false)
  }
  const onKey = (e: KeyboardEvent) => {
    const n = shown.length
    if (!n) return
    const step: Record<string, number> = { ArrowDown: cur + 1, ArrowUp: cur - 1, Home: 0, End: n - 1, PageDown: cur + 5, PageUp: cur - 5 }
    if (e.key in step) {
      e.preventDefault()
      const to = step[e.key]
      const next = e.key === 'ArrowDown' || e.key === 'ArrowUp' ? (to + n) % n : Math.max(0, Math.min(n - 1, to))
      setActive(next)
      reveal(next)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      pick(shown[cur].exe)
    }
  }

  return (
    <Popover
      open={open}
      onOpenChange={(o) => {
        setOpen(o)
        if (o) {
          setQ('')
          setActive(0)
          void load()
        }
      }}
    >
      <PopoverTrigger
        render={
          <button type="button" className="btn ghost" disabled={disabled}>
            <AppWindow size={15} aria-hidden />
            {t('Pick an app')}
          </button>
        }
      />
      <PopoverContent align="end" sideOffset={8} initialFocus={input} className={`hy-dlg app-pop${dark}`}>
        <div className="ap-search">
          <Search size={18} aria-hidden />
          <input
            ref={input}
            role="combobox"
            aria-expanded={shown.length > 0}
            aria-controls={`${id}-list`}
            aria-activedescendant={cur >= 0 ? optId(cur) : undefined}
            aria-autocomplete="list"
            aria-label={t('Search running apps')}
            placeholder={t('Search running apps')}
            spellCheck={false}
            autoComplete="off"
            value={q}
            onChange={(e) => {
              setQ(e.target.value)
              setActive(0)
              if (list.current) list.current.scrollTop = 0
            }}
            onKeyDown={onKey}
          />
          {q && (
            <button
              type="button"
              className="ap-clear"
              aria-label={t('Clear search')}
              onClick={() => {
                setQ('')
                input.current?.focus()
              }}
            >
              <X size={16} aria-hidden />
            </button>
          )}
        </div>
        <div className="ap-sub" id={`${id}-h`}>
          {t('Running apps')}
          {apps !== null && apps.length > 0 && <span className="ap-n">{needle ? `${shown.length}/${apps.length}` : apps.length}</span>}
        </div>
        {apps === null ? (
          <div className="ap-list" role="status" aria-label={t('Looking for running apps…')}>
            {[0, 1, 2].map((i) => (
              <div key={i} className="ap-item ap-skel" aria-hidden>
                <span className="ap-ico" />
                <span className="ap-txt">
                  <i />
                  <i />
                </span>
              </div>
            ))}
          </div>
        ) : shown.length === 0 ? (
          <div className="ap-empty" role="status">
            <span className="ap-empty-ico" aria-hidden>
              {apps.length ? <SearchX size={20} /> : <AppWindow size={20} />}
            </span>
            <b>{apps.length ? t('No running app matches “{q}”', { q: q.trim() }) : t('No running apps found')}</b>
            <small>{SYSTEM === 'macos' ? t('Open the app first, then look again.') : apps.length ? t('Try another name, or browse for the file.') : t('Browse for the app file instead.')}</small>
          </div>
        ) : (
          <ul ref={list} className="ap-list" role="listbox" id={`${id}-list`} aria-labelledby={`${id}-h`}>
            {shown.map((a, i) => (
              <li
                key={a.exe}
                id={optId(i)}
                role="option"
                aria-selected={i === cur}
                className="ap-item"
                onMouseMove={() => i !== cur && setActive(i)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => pick(a.exe)}
              >
                <span className="ap-ico" aria-hidden style={a.icon ? { background: 'none' } : undefined}>
                  {a.icon ? <img src={a.icon} width={32} height={32} alt="" draggable={false} /> : <AppWindow size={20} />}
                </span>
                <span className="ap-txt">
                  <b>
                    <Highlight text={a.name} q={needle} />
                  </b>
                  <small title={a.path || undefined}>
                    <Highlight text={appDetail(a)} q={needle} />
                  </small>
                </span>
                <CornerDownLeft className="ap-enter" size={16} aria-hidden />
              </li>
            ))}
          </ul>
        )}
        {/* A Mac's file dialog gives the .app folder, not the program in it that rules match. */}
        {SYSTEM !== 'macos' && (
          <div className="ap-foot">
            <button type="button" className="ap-browse" onClick={() => file.current?.click()}>
              <FolderOpen size={18} aria-hidden />
              {t('Browse for an app')}
            </button>
            <input
              ref={file}
              type="file"
              accept={SYSTEM === 'windows' ? '.exe' : undefined}
              hidden
              onChange={(e) => {
                const f = e.target.files?.[0]
                e.target.value = ''
                if (f) pick(f.name)
              }}
            />
          </div>
        )}
      </PopoverContent>
    </Popover>
  )
}

/** One rule of the user's own. The handle moves it, also with the arrow keys, and the action changes in place. */
function RuleRow({ rule, onDrop, onStep, onChange, onRemove }: { rule: Rule; onDrop: () => void; onStep: (by: -1 | 1) => void; onChange: (change: Partial<Rule>) => void; onRemove: () => void }) {
  const dark = useDark()
  const drag = useDragControls()
  const [lifted, setLifted] = useState(false)
  const reduceMotion = useReduceMotion()
  const { main, sub } = describeMatcher(rule.match)
  const Now = ACTIONS.find((a) => a.value === rule.action) ?? ACTIONS[0]
  return (
    <Reorder.Item as="li" value={rule.id} className={`${rule.enabled ? '' : 'off'}${lifted ? ' lift' : ''}`} onDragStart={() => setLifted(true)} dragListener={false} dragControls={drag} onDragEnd={() => {
        setLifted(false)
        onDrop()
      }} transition={reduceMotion ? { duration: 0 } : { type: 'spring', visualDuration: 0.25, bounce: 0 }}>
      <button
        type="button"
        className="grip"
        aria-label={t('Move {site}. Drag it, or use the up and down arrow keys.', { site: main })}
        onPointerDown={(e) => drag.start(e)}
        onKeyDown={(e) => {
          if (e.key !== 'ArrowUp' && e.key !== 'ArrowDown') return
          e.preventDefault()
          onStep(e.key === 'ArrowUp' ? -1 : 1)
        }}
      >
        <GripVertical size={16} aria-hidden />
      </button>
      <span className="rm">
        <b>{main}</b>
        <small>{sub}</small>
      </span>
      <DropdownMenu>
        <DropdownMenuTrigger render={<button type="button" className="rule-way" data-way={rule.action} aria-label={`${main}: ${Now.label}`} />}>
          <Now.Icon size={15} aria-hidden />
          {Now.label}
          <ChevronDown size={14} aria-hidden />
        </DropdownMenuTrigger>
        <DropdownMenuContent className={`hy-menu who-menu${dark}`} align="end" sideOffset={6}>
          <DropdownMenuRadioGroup value={rule.action} onValueChange={(a) => a !== rule.action && onChange({ action: a as RuleAction })}>
            {ACTIONS.map(({ value, label, Icon, what }) => (
              <DropdownMenuRadioItem key={value} value={value} closeOnClick>
                <Icon size={18} aria-hidden />
                <span>
                  <b>{label}</b>
                  <small>{what()}</small>
                </span>
                {value === rule.action && <Check size={16} aria-hidden />}
              </DropdownMenuRadioItem>
            ))}
          </DropdownMenuRadioGroup>
        </DropdownMenuContent>
      </DropdownMenu>
      <span className="ra">
        <Switch checked={rule.enabled} onCheckedChange={(enabled) => onChange({ enabled })} aria-label={t('Use the rule for {site}', { site: main })} className="data-checked:bg-[var(--accent)]" />
        <button type="button" className="icon-btn danger" aria-label={t('Delete the rule for {site}', { site: main })} onClick={onRemove}>
          <Trash2 size={14} />
        </button>
      </span>
    </Reorder.Item>
  )
}

export default function Rules({ ctx }: { ctx: PageCtx }) {
  const { settings, save, saving } = useSettings(ctx)
  const [draft, setDraft] = useState('')
  // Only Windows names end in .exe, so elsewhere a picked app has to be marked as one.
  const [picked, setPicked] = useState('')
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
    if (await setRules([...rules, { id: '', match: SYSTEM !== 'windows' && text === picked ? `process:${text}` : text, action, enabled: true }], ctx.snap?.conn.phase === 'on' ? t('Rule added and applied') : t('Rule added'))) setDraft('')
  }

  // The order on screen while a rule is dragged. Otherwise the saved one.
  const [dragged, setDragged] = useState<string[] | null>(null)
  const saved = userRules.map((r) => r.id)
  const order = dragged && dragged.length === saved.length && dragged.every((id) => saved.includes(id)) ? dragged : saved
  const setOrder = (next: string[]) => setDragged(next)
  /** Puts your own rules in this order. Preset rules aren't listed here and keep their places. */
  const place = (ids: string[]) => {
    setDragged(null)
    if (ids.every((id, i) => id === saved[i])) return
    const left = ids.map((id) => userRules.find((r) => r.id === id)!)
    void setRules(rules.map((r) => (r.preset ? r : left.shift()!)))
  }
  const step = (i: number, by: -1 | 1) => {
    if (!saved[i + by]) return
    const next = [...saved]
    ;[next[i], next[i + by]] = [next[i + by], next[i]]
    place(next)
  }

  const presetOn = (id: string) => rules.some((r) => r.preset === id && r.enabled)
  const togglePreset = (id: string, on: boolean) => {
    const p = presets.find((x) => x.id === id)
    if (!p) return
    const rest = rules.filter((r) => r.preset !== id)
    void setRules(on ? [...rest, ...p.matchers.map((m) => ({ id: '', match: m, action: p.action, enabled: true, preset: id }))] : rest, on ? t('{name}: on', { name: t(p.name) }) : t('{name}: off', { name: t(p.name) }))
  }

  const vpn = modeOf(ctx.snap?.conn) === 'vpn'
  const verdict = useMemo(() => {
    const host = hostOf(probe)
    if (!host) return null
    if (alwaysDirect(host, vpn)) return { route: 'direct', why: t('Private and local addresses always go direct.') }
    if (mode === 'global') return { route: 'proxy', why: t('Global mode sends everything through the proxy.') }
    const hit = rules.find((r) => r.enabled && matches(r.match, host))
    if (hit) {
      const preset = presets.find((p) => p.id === hit.preset)
      return { route: hit.action, why: preset ? t('Matched by the preset “{name}”.', { name: t(preset.name) }) : t('Matched by your rule for {site}.', { site: describeMatcher(hit.match).main }) }
    }
    return { route: 'proxy', why: t('No rule matches, so it goes through the proxy.') }
  }, [probe, rules, mode, presets, vpn])

  return (
    <div className="pg">
      <PageHead title={t('Rules')} sub={mode === 'global' ? t('Everything goes through the proxy') : t('{n} active. The first match wins, and the rest goes through the proxy.', { n: activeRules(rules) })}>
        <Choice
          label={t('Routing mode')}
          value={mode}
          disabled={!settings || saving}
          onChange={(m) => settings && save({ ...settings, routing: { ...settings.routing, mode: m } }, m === 'global' ? t('Everything now goes through the proxy') : t('Rules are on'))}
          items={[
            { value: 'rules', label: t('Use rules') },
            { value: 'global', label: t('Global') },
          ]}
        />
      </PageHead>

      <div className="stack">
        <form
          className="card addrule"
          onSubmit={(e) => {
            e.preventDefault()
            void add()
          }}
        >
          <div className="add-field">
            <input value={draft} onChange={(e) => setDraft(e.target.value)} placeholder={`example.com, 10.0.0.0/8${SYSTEM === 'windows' ? ', Telegram.exe' : ''}`} aria-label={t('Site, address or app')} spellCheck={false} disabled={!settings} />
            <AppPicker
              ctx={ctx}
              disabled={!settings}
              onPick={(name) => {
                setDraft(name)
                setPicked(name)
              }}
            />
            <span className="add-wrap" title={!draft.trim() ? t('Type a site, address or app first') : undefined}>
              <button className="btn primary" type="submit" disabled={!draft.trim() || saving || !settings}>
                {t('Add rule')}
              </button>
            </span>
          </div>
          <div className="way">
            <Segments label={t('What to do')} value={action} onChange={setAction} items={ACTIONS} />
            <p aria-live="polite">{ACTIONS.find((a) => a.value === action)?.what()}</p>
          </div>
        </form>

        <section className="card" aria-label={t('Your rules')}>
          <div className="card-h">
            <h2>{t('Your rules')}</h2>
            <span className="card-note">{t('Drag a rule by its dots to move it.')}</span>
          </div>
          {userRules.length === 0 ? (
            <div className="card-empty">
              {t('No rules yet. Add one above, or open')} <button className="btn link inline" onClick={() => ctx.go('activity')}>{t('Activity')}</button> {t('and pick a site your apps already use.')}
            </div>
          ) : (
            <Reorder.Group as="ol" axis="y" className="rules" values={order} onReorder={setOrder}>
              {order.map((id, i) => {
                const r = userRules.find((x) => x.id === id)
                return r && <RuleRow key={id} rule={r} onDrop={() => place(order)} onStep={(by) => step(i, by)} onChange={(change) => void setRules(rules.map((x) => (x.id === id ? { ...x, ...change } : x)))} onRemove={() => void setRules(rules.filter((x) => x.id !== id), t('Removed {name}', { name: describeMatcher(r.match).main }))} />
              })}
            </Reorder.Group>
          )}
        </section>

        <section className="card" aria-label={t('Presets')}>
          <div className="card-h">
            <h2>{t('Presets')}</h2>
            <span className="card-note">{t('Built in, no downloads')}</span>
          </div>
          <div className="grp">
            {presets.map((p) => (
              <label className="preset" key={p.id}>
                <span>
                  <b>{t(p.name)}</b>
                  <small>{t(p.description)}</small>
                </span>
                <Switch checked={presetOn(p.id)} disabled={saving || !settings} onCheckedChange={(v) => togglePreset(p.id, v)} aria-label={t(p.name)} className="data-checked:bg-[var(--accent)]" />
              </label>
            ))}
          </div>
          <p className="card-note" style={{ marginTop: 10, display: 'flex', gap: 6 }}>
            <Info size={14} style={{ flex: 'none', marginTop: 2 }} aria-hidden />
            {t('Private networks (your router, 192.168.x.x, 10.x.x.x) always go direct, whatever the rules say.')}
          </p>
        </section>

        <section className="card" aria-label={t('Check a site')}>
          <div className="card-h">
            <h2>{t('Where would a site go?')}</h2>
          </div>
          <label className="field">
            <Search size={15} aria-hidden />
            <input value={probe} onChange={(e) => setProbe(e.target.value)} placeholder={t('Type a site, for example shaparak.ir')} aria-label={t('Site to check')} />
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
