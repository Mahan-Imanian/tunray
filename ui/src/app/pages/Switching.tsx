// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { Check, ChevronDown, Folder, Plus, Search, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Choice } from '../controls'
import { COUNTRIES, countryOf, countryTerms, startsWord } from '../country'
import { FlagIcon } from '../Flag'
import { countryName, getLang, t, useLang } from '../i18n'
import { useDark } from '../theme'
import type { ServerView, Settings, SwitchRules } from '../types'

export const DEFAULT_RULES: SwitchRules = { groups: 'any', group_list: [], countries: 'any', country_list: [], avoid: [], avoid_home: true, home: null }

type Item = { id: string; label: string; icon: ReactNode; count: number; words: string }

/** A searchable list to turn things on and off in, or to pick one from with `single`. */
function ListPicker({ items, chosen, onPick, trigger, search, empty, single }: { items: Item[]; chosen: string[]; onPick: (id: string) => void; trigger: ReactNode; search: string; empty: string; single?: boolean }) {
  const dark = useDark()
  const [open, setOpen] = useState(false)
  const [q, setQ] = useState('')
  const [active, setActive] = useState(0)
  const input = useRef<HTMLInputElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const id = useId()
  const needle = q.trim().toLowerCase()
  const shown = needle ? items.filter((i) => startsWord(i.words, needle)) : items
  const cur = Math.min(active, shown.length - 1)

  const pick = (i: Item) => {
    onPick(i.id)
    if (single) setOpen(false)
  }
  const onKey = (e: KeyboardEvent) => {
    const n = shown.length
    if (!n) return
    const step: Record<string, number> = { ArrowDown: (cur + 1) % n, ArrowUp: (cur - 1 + n) % n, PageDown: Math.min(n - 1, cur + 7), PageUp: Math.max(0, cur - 7) }
    if (e.key in step) {
      e.preventDefault()
      setActive(step[e.key])
      list.current?.querySelectorAll('[role=option]')[step[e.key]]?.scrollIntoView({ block: 'nearest' })
    } else if (e.key === 'Enter') {
      e.preventDefault()
      pick(shown[cur])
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
        }
      }}
    >
      <PopoverTrigger render={trigger as React.ReactElement} />
      <PopoverContent align="start" sideOffset={8} initialFocus={input} className={`hy-dlg app-pop sw-pop${dark}`}>
        <div className="ap-search">
          <Search size={16} aria-hidden />
          <input
            ref={input}
            role="combobox"
            aria-expanded={shown.length > 0}
            aria-controls={`${id}-l`}
            aria-activedescendant={cur >= 0 ? `${id}-${cur}` : undefined}
            aria-autocomplete="list"
            aria-label={search}
            placeholder={search}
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
        </div>
        {shown.length === 0 ? (
          <p className="sw-none" role="status">
            {needle ? t('Nothing matches.') : empty}
          </p>
        ) : (
          <ul ref={list} className="ap-list" role="listbox" aria-multiselectable={!single || undefined} aria-label={search} id={`${id}-l`}>
            {shown.map((it, i) => (
              <li key={it.id} id={`${id}-${i}`} role="option" aria-selected={chosen.includes(it.id)} data-at={i === cur || undefined} className="sw-item" onMouseMove={() => i !== cur && setActive(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => pick(it)}>
                {it.icon}
                <span className="sw-name">{it.label}</span>
                {it.count > 0 && <span className="sw-count">{it.count === 1 ? t('1 server') : t('{n} servers', { n: it.count })}</span>}
                <Check className="sw-tick" size={16} aria-hidden />
              </li>
            ))}
          </ul>
        )}
      </PopoverContent>
    </Popover>
  )
}

/** What was picked, each with a button to take it out, and a button to add more. */
function Chips({ items, chosen, onChange, add, search, empty, disabled, label }: { items: Item[]; chosen: string[]; onChange: (v: string[]) => void; add: string; search: string; empty: string; disabled: boolean; label: string }) {
  const toggle = (id: string) => onChange(chosen.includes(id) ? chosen.filter((c) => c !== id) : [...chosen, id])
  return (
    <div className="sw-chips" role="group" aria-label={label}>
      {chosen.map((id) => {
        const it = items.find((i) => i.id === id)
        return (
          <span key={id} className="sw-chip">
            {it?.icon}
            <span className="sw-name">{it?.label ?? id}</span>
            <button type="button" disabled={disabled} aria-label={t('Remove {name}', { name: it?.label ?? id })} onClick={() => toggle(id)}>
              <X size={14} aria-hidden />
            </button>
          </span>
        )
      })}
      <ListPicker
        items={items}
        chosen={chosen}
        onPick={toggle}
        search={search}
        empty={empty}
        trigger={
          <button type="button" className="btn ghost sw-add" disabled={disabled}>
            <Plus size={15} aria-hidden />
            {add}
          </button>
        }
      />
    </div>
  )
}

export function Switching({ settings, servers, home, disabled, put, switchClass }: { settings: Settings | null; servers: ServerView[]; home: string | null; disabled: boolean; put: (patch: Partial<Settings>, done?: string) => void; switchClass: string }) {
  const lang = useLang()
  const rules = { ...DEFAULT_RULES, ...settings?.switching }
  const set = (patch: Partial<SwitchRules>) => put({ switching: { ...rules, ...patch } })

  const countries = useMemo(() => {
    const n = new Map<string, number>()
    for (const s of servers) {
      const c = s.country ?? countryOf(s.name)
      if (c) n.set(c, (n.get(c) ?? 0) + 1)
    }
    const by = new Intl.Collator(getLang())
    return COUNTRIES.map((c): Item => ({ id: c, label: countryName(c) ?? c, icon: <FlagIcon country={c} />, count: n.get(c) ?? 0, words: `${countryTerms(c)} ${countryName(c) ?? ''}`.toLowerCase() })).sort((a, b) => Number(b.count > 0) - Number(a.count > 0) || by.compare(a.label, b.label))
    // eslint-disable-next-line react-hooks/exhaustive-deps -- the names follow the language
  }, [servers, lang])
  const groups = useMemo(() => {
    const n = new Map<string, number>()
    for (const s of servers) n.set(s.group, (n.get(s.group) ?? 0) + 1)
    return [...n].map(([g, count]): Item => ({ id: g, label: g, icon: <Folder size={16} aria-hidden />, count, words: g.toLowerCase() }))
  }, [servers])

  const open = servers.filter((s) => !s.by_hand).length
  const homeItems = useMemo((): Item[] => [{ id: '', label: t('Automatic'), icon: <span className="sw-flag" />, count: 0, words: t('Automatic').toLowerCase() }, ...countries.map((c) => ({ ...c, count: 0 }))], [countries])
  const homeName = countryName(rules.home ?? home)

  return (
    <div className="srows">
      <label className="srow">
        <span>
          <b>{t('Recover on its own')}</b>
          <small>{t('If your server stops answering, or after sleep or a network change, TunRay reconnects it, then tries the other servers the rules below allow, its own group first. The connection stays up until a replacement answers.')}</small>
        </span>
        <Switch checked={settings?.auto_switch ?? true} disabled={disabled} onCheckedChange={(v) => put({ auto_switch: v })} aria-label={t('Recover on its own')} className={switchClass} />
      </label>
      <label className="srow">
        <span>
          <b>{t('Never switch to my own country')}</b>
          <small>{t("Skips servers that show sites the country you're in. That includes WARP, which keeps your country. A server you connected to yourself in your own country stays allowed.")}</small>
        </span>
        <Switch checked={rules.avoid_home} disabled={disabled} onCheckedChange={(v) => set({ avoid_home: v })} aria-label={t('Never switch to my own country')} className={switchClass} />
      </label>
      {rules.avoid_home && (
        <div className="srow nested">
          <span>
            <b>{t('Your country')}</b>
            <small>{homeName ? t('TunRay reads it over your own internet while no VPN is on. Pick it yourself if this is wrong.') : t("TunRay couldn't tell yet, so this rule isn't working. Pick your country.")}</small>
          </span>
          <ListPicker
            single
            items={homeItems}
            chosen={[rules.home ?? '']}
            onPick={(id) => set({ home: id || null })}
            search={t('Search countries')}
            empty=""
            trigger={
              <button type="button" className="picker set-pick" disabled={disabled} aria-label={t('Your country')}>
                <span className="sw-cur">
                  {homeName && <FlagIcon country={rules.home ?? home} />}
                  <span className="picker-cur">{rules.home ? homeName : homeName ? t('Automatic: {name}', { name: homeName }) : t('Pick a country')}</span>
                </span>
                <ChevronDown size={16} aria-hidden />
              </button>
            }
          />
        </div>
      )}
      <div className="srow">
        <span>
          <b>{t('Countries to switch to')}</b>
          <small>{rules.countries === 'same' ? t('Only servers in the country of the server you connected to.') : rules.countries === 'only' ? t('Only servers in the countries you add here.') : t('Any country, apart from the ones you rule out.')}</small>
        </span>
        <Choice
          label={t('Countries to switch to')}
          value={rules.countries}
          disabled={disabled}
          onChange={(v) => set({ countries: v })}
          items={[
            { value: 'any', label: t('Any country') },
            { value: 'same', label: t('Same country') },
            { value: 'only', label: t('Only these') },
          ]}
        />
        {rules.countries === 'only' && <Chips label={t('Countries to switch to')} items={countries} chosen={rules.country_list} onChange={(v) => set({ country_list: v })} add={t('Add a country')} search={t('Search countries')} empty="" disabled={disabled} />}
      </div>
      <div className="srow">
        <span>
          <b>{t('Countries to never switch to')}</b>
          <small>{t('These are always skipped, whatever the other rules allow.')}</small>
        </span>
        <Chips label={t('Countries to never switch to')} items={countries} chosen={rules.avoid} onChange={(v) => set({ avoid: v })} add={t('Add a country')} search={t('Search countries')} empty="" disabled={disabled} />
      </div>
      <div className="srow">
        <span>
          <b>{t('Groups to switch to')}</b>
          <small>{rules.groups === 'own' ? t('Only servers in the group of the server you connected to.') : rules.groups === 'only' ? t('Only servers in the groups you add here.') : t('Another group is used only when none of its own answers, and TunRay goes back once one does.')}</small>
        </span>
        <Choice
          label={t('Groups to switch to')}
          value={rules.groups}
          disabled={disabled}
          onChange={(v) => set({ groups: v })}
          items={[
            { value: 'any', label: t('Any group') },
            { value: 'own', label: t('Same group') },
            { value: 'only', label: t('Only these') },
          ]}
        />
        {rules.groups === 'only' && <Chips label={t('Groups to switch to')} items={groups} chosen={rules.group_list} onChange={(v) => set({ group_list: v })} add={t('Add a group')} search={t('Search groups')} empty={t('Your groups show here once you add servers.')} disabled={disabled} />}
      </div>
      {servers.length > 0 && (
        <p className={`set-note${open ? '' : ' sw-warn'}`} role="status">
          {open ? t('TunRay can pick {n} of your {total} servers by itself right now.', { n: open, total: servers.length }) : t("None of your servers fits these rules, so TunRay won't pick one by itself.")} {t('Test your servers to read the country of each.')}
        </p>
      )}
    </div>
  )
}
