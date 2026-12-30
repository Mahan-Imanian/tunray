// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useId, useMemo, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { Check, ChevronDown, Folder, Globe, Plus, Search, X } from 'lucide-react'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { Choice } from '../controls'
import { Group, Row, Rows, Toggle } from './SettingsParts'
import { COUNTRIES, countryOf, countryTerms, startsWord } from '../country'
import { FlagIcon } from '../Flag'
import { countryName, getLang, t, useLang } from '../i18n'
import { useDark } from '../theme'
import type { ServerView, Settings, SwitchRules } from '../types'

export const DEFAULT_RULES: SwitchRules = { groups: 'any', group_list: [], countries: 'any', country_list: [], avoid: [], avoid_home: true, home: null }

type Item = { id: string; label: string; icon: ReactNode; count: number; words: string }

/** Stands in for the flag while the country isn't known. */
const NoFlag = () => (
  <span className="sw-flag none">
    <Globe size={13} aria-hidden />
  </span>
)

const FIRST_ROWS = 12
/** The height of a row in px, as .sw-item has it. */
const ROW = 40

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
  // Every flag at once would hold the list back, so rows are drawn as they come near.
  const [drawn, setDrawn] = useState(FIRST_ROWS)
  const reach = (row: number) => row + 8 > drawn && setDrawn(row + 24)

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
      const to = step[e.key]
      const box = list.current
      setActive(to)
      reach(to)
      if (box) box.scrollTop = Math.min(to * ROW, Math.max(box.scrollTop, (to + 1) * ROW - box.clientHeight))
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
          setDrawn(FIRST_ROWS)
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
          <ul ref={list} className="ap-list" role="listbox" aria-multiselectable={!single || undefined} aria-label={search} id={`${id}-l`} onScroll={(e) => reach(Math.ceil((e.currentTarget.scrollTop + e.currentTarget.clientHeight) / ROW))}>
            {shown.slice(0, drawn).map((it, i) => (
              <li key={it.id} id={`${id}-${i}`} role="option" aria-selected={chosen.includes(it.id)} data-at={i === cur || undefined} className="sw-item" onMouseMove={() => i !== cur && setActive(i)} onMouseDown={(e) => e.preventDefault()} onClick={() => pick(it)}>
                {it.icon}
                <span className="sw-name">{it.label}</span>
                {it.count > 0 && <span className="sw-count">{it.count === 1 ? t('1 server') : t('{n} servers', { n: it.count })}</span>}
                <Check className="sw-tick" size={16} aria-hidden />
              </li>
            ))}
            {shown.length > drawn && <li aria-hidden style={{ height: (shown.length - drawn) * ROW }} />}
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

export function Switching({ settings, servers, home, disabled, put }: { settings: Settings | null; servers: ServerView[]; home: string | null; disabled: boolean; put: (patch: Partial<Settings>, done?: string) => void }) {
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
  const seenName = countryName(home)
  const homeItems = useMemo(
    (): Item[] => [
      { id: '', label: seenName ? t('Automatic: {name}', { name: seenName }) : t('Automatic'), icon: seenName ? <FlagIcon country={home} /> : <NoFlag />, count: 0, words: `${t('Automatic')} automatic`.toLowerCase() },
      ...countries.map((c) => ({ ...c, count: 0 })),
    ],
    [countries, seenName, home],
  )
  const homeName = countryName(rules.home ?? home)

  return (
    <>
      <Group>
        <Rows>
      <Toggle id="recover" title={t('Recover on its own')} desc={t('Reconnects, then tries other servers, when yours stops answering.')} help={t('If your server stops answering, or after sleep or a network change, TunRay reconnects it, then tries the other servers the rules below allow, its own group first. The connection stays up until a replacement answers.')} checked={settings?.auto_switch ?? true} disabled={disabled} onChange={(v) => put({ auto_switch: v })} />
      <Toggle id="home" title={t('Never switch to my own country')} desc={t("Skips servers that show sites the country you're in.")} help={t("Skips servers that show sites the country you're in. That includes WARP, which keeps your country. A server you connected to yourself in your own country stays allowed.")} checked={rules.avoid_home} disabled={disabled} onChange={(v) => set({ avoid_home: v })} />
      {rules.avoid_home && (
        <Row nested title={t('Your country')} desc={homeName ? t('TunRay reads it over your own internet while no VPN is on. Pick it yourself if this is wrong.') : t("TunRay couldn't tell yet, so this rule isn't working. Pick your country.")}>
          <ListPicker
            single
            items={homeItems}
            chosen={[rules.home ?? '']}
            onPick={(id) => set({ home: id || null })}
            search={t('Search countries')}
            empty=""
            trigger={
              <button type="button" className="picker set-pick home" disabled={disabled} aria-label={`${t('Your country')}: ${homeName ?? t('Not known yet')}`}>
                <span className="sw-cur">
                  {homeName ? <FlagIcon country={rules.home ?? home} /> : <NoFlag />}
                  <span className="picker-cur">
                    <b>{homeName ?? t('Pick a country')}</b>
                    <small>{rules.home ? t('Picked by you') : homeName ? t('Found automatically') : t('Not known yet')}</small>
                  </span>
                </span>
                <ChevronDown size={16} aria-hidden />
              </button>
            }
          />
        </Row>
      )}
        </Rows>
      </Group>
      <Group title={t('Where it may go')}>
        <Rows>
      <Row id="countries" title={t('Countries to switch to')} desc={rules.countries === 'same' ? t('Only servers in the country of the server you connected to.') : rules.countries === 'only' ? t('Only servers in the countries you add here.') : t('Any country, apart from the ones you rule out.')}>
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
      </Row>
      <Row id="avoid" title={t('Countries to never switch to')} desc={t('These are always skipped, whatever the other rules allow.')}>
        <Chips label={t('Countries to never switch to')} items={countries} chosen={rules.avoid} onChange={(v) => set({ avoid: v })} add={t('Add a country')} search={t('Search countries')} empty="" disabled={disabled} />
      </Row>
      <Row id="groups" title={t('Groups to switch to')} desc={rules.groups === 'own' ? t('Only servers in the group of the server you connected to.') : rules.groups === 'only' ? t('Only servers in the groups you add here.') : t('Another group is used only when none of its own answers, and TunRay goes back once one does.')}>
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
      </Row>
        </Rows>
      {servers.length > 0 && (
        <p className={`set-note${open ? '' : ' sw-warn'}`} role="status">
          {open ? t('TunRay can pick {n} of your {total} servers by itself right now.', { n: open, total: servers.length }) : t("None of your servers fits these rules, so TunRay won't pick one by itself.")} {t('Test your servers to read the country of each.')}
        </p>
      )}
      </Group>
    </>
  )
}
