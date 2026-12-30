// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from 'react'
import { animate, motion } from 'motion/react'
import { toast } from 'sonner'
import { ERROR_MS } from '../notify'
import { isTauri, openLink, revealReport, setAutostart, setTraySpeed } from '../backend'
import { UpdateCard } from '../UpdateUI'
import { useUpdates } from '../updates'
import { ArrowDown, ArrowRight, ArrowUp, Cable, Check, ChevronDown, ChevronRight, Cloud, Cpu, FileJson, ExternalLink, EyeOff, FileDown, Gauge, Globe, Heart, HeartPulse, Info, Keyboard, Languages, Link2, Lock, MapPin, Minus, Monitor, Plug, RefreshCw, Route, Rss, ShieldCheck, SlidersHorizontal, Unplug, Waypoints, Zap } from 'lucide-react'
import { Choice, StateGlyph } from '../controls'
import { MODE_LABEL, modeOf, type PageCtx } from './common'
import { Picker } from '../Picker'
import { useEdges } from '../useEdges'
import { useSettings, useShellPrefs } from './useSettings'
import { Subscriptions } from './Subscriptions'
import { Switching } from './Switching'
import { DirectTest } from './DirectTest'
import { GlobalShortcuts } from './Hotkeys'
import { BackupRows } from './Backup'
import { Group, Row, Rows, Toggle } from './SettingsParts'
import { PAGE_NAME, openSettingsAt, useSettingsAt, type At, type SettingsPage } from './settingsIndex'
import { KeyMap, SHORTCUTS } from '../KeyMap'
import { DropdownMenu, DropdownMenuContent, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuTrigger } from '@/components/ui/dropdown-menu'
import google from '../../assets/probe-google.svg?no-inline'
import cloudflare from '../../assets/probe-cloudflare.svg?no-inline'
import microsoft from '../../assets/probe-microsoft.svg?no-inline'
import logo from '../../assets/tunray.png'
import coffee from '../../assets/buy-me-a-coffee.png'
import type { Fragment, Settings as SettingsT } from '../types'
import { countryName, LANGS, rate, setLang, t, useLang } from '../i18n'
import { useDark } from '../theme'
import { turnOnVpn } from '../vpnService'
import { setReduceMotion, useReduceMotion } from '../motion'
import { setThemePref, useThemePref, type ThemePref } from '../theme'

/** The sections, top to bottom. */
const NAV: [SettingsPage, typeof Cpu][] = [
  ['general', SlidersHorizontal],
  ['connection', Waypoints],
  ['ports', Cable],
  ['switching', Route],
  ['subscriptions', Rss],
  ['testing', Gauge],
  ['censorship', EyeOff],
  ['engine', Cpu],
  ['privacy', Lock],
  ['keyboard', Keyboard],
  ['about', Info],
]

// Kept between visits, so Settings opens where it was left.
let lastTop = 0
let shown: At | null = null

const CONCURRENCY = [1, 2, 4, 8, 12, 16, 24, 32, 48, 64]
const SPEED_URL = 'https://speed.cloudflare.com/__down?bytes={bytes}'
// A saved size outside these, such as the 25 MB offered before, stays shown in its place.
const SPEED_MB = ['1', '2', '5', '10']
const probeHost = (u: string) => {
  try {
    return new URL(u).host || u
  } catch {
    return u
  }
}

/** v2rayN's values, the ones most often reported working in Iran. */
const FRAGMENT_PRESET: Fragment = { packets: 'tlshello', length: [100, 200], delay: [10, 20] }
const FINGERPRINTS = [
  { value: '', get label() { return t('Xray default') } },
  { value: 'chrome', label: 'Chrome' },
  { value: 'firefox', label: 'Firefox' },
  { value: 'safari', label: 'Safari' },
  { value: 'edge', label: 'Edge' },
  { value: 'random', get label() { return t('Random') } },
  { value: 'unsafe', get label() { return t('No disguise') } },
]
const showRange = ([a, b]: [number, number]) => (a === b ? String(a) : `${a}-${b}`)
/** "a-b" or "a", whole numbers, a no more than b. */
function readRange(v: string): [number, number] | null {
  const m = /^\s*(\d{1,5})\s*(?:-\s*(\d{1,5})\s*)?$/.exec(v)
  if (!m) return null
  const a = Number(m[1])
  const b = m[2] == null ? a : Number(m[2])
  return a <= b ? [a, b] : null
}

/** The split's three ranges. The engine checks them again and says what's wrong. */
function FragmentFields({ value, disabled, onSave }: { value: Fragment; disabled: boolean; onSave: (f: Fragment) => void }) {
  const [packets, setPackets] = useState<string | null>(null)
  const [length, setLength] = useState<string | null>(null)
  const [delay, setDelay] = useState<string | null>(null)
  const p = packets ?? value.packets
  const l = length ?? showRange(value.length)
  const d = delay ?? showRange(value.delay)
  const lr = readRange(l)
  const dr = readRange(d)
  const pr = p.trim() === 'tlshello' || readRange(p) != null
  const ok = pr && lr != null && dr != null
  const changed = p.trim() !== value.packets || l.trim() !== showRange(value.length) || d.trim() !== showRange(value.delay)
  const reset = () => {
    setPackets(null)
    setLength(null)
    setDelay(null)
  }
  const preset = value.packets === FRAGMENT_PRESET.packets && showRange(value.length) === showRange(FRAGMENT_PRESET.length) && showRange(value.delay) === showRange(FRAGMENT_PRESET.delay)
  return (
    <form
      className="frag-form"
      onSubmit={(e) => {
        e.preventDefault()
        if (!ok || !lr || !dr) return
        const r = readRange(p)
        onSave({ packets: r ? `${r[0]}-${r[1]}` : 'tlshello', length: lr, delay: dr })
        reset()
      }}
    >
      <label className="field labeled">
        <span className="fl">{t('Which packets')}</span>
        <input value={p} onChange={(e) => setPackets(e.target.value)} placeholder="tlshello" disabled={disabled} spellCheck={false} aria-invalid={!pr || undefined} />
      </label>
      <label className="field labeled">
        <span className="fl">{t('Piece size, bytes')}</span>
        <input value={l} onChange={(e) => setLength(e.target.value)} placeholder="100-200" disabled={disabled} spellCheck={false} inputMode="numeric" aria-invalid={!lr || undefined} />
      </label>
      <label className="field labeled">
        <span className="fl">{t('Pause, ms')}</span>
        <input value={d} onChange={(e) => setDelay(e.target.value)} placeholder="10-20" disabled={disabled} spellCheck={false} inputMode="numeric" aria-invalid={!dr || undefined} />
      </label>
      <button className="btn primary" type="submit" disabled={disabled || !ok || !changed}>
        {t('Save')}
      </button>
      {!ok && (
        <small className="frag-note" role="alert">
          {!pr ? t('For the packets, use tlshello or a range such as 1-3') : t('Use a number or a range with the smaller number first, such as 100-200')}
        </small>
      )}
      {!preset && (
        <button
          className="btn ghost"
          type="button"
          disabled={disabled}
          onClick={() => {
            reset()
            onSave(FRAGMENT_PRESET)
          }}
        >
          {t('Use the usual values')}
        </button>
      )}
    </form>
  )
}

/** A whole number in a range. A value outside it stays in the field with the reason, and Esc brings the saved one back. */
function NumberField({ label, value, min, max, hint, unit, before, disabled, onCommit }: { label: string; value: number | null; min: number; max: number; hint: string; unit?: string; before?: string; disabled: boolean; onCommit: (v: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null)
  const [bad, setBad] = useState(false)
  const id = useId()
  const reset = () => {
    setDraft(null)
    setBad(false)
  }
  const commit = () => {
    if (draft == null) return
    const n = Number(draft)
    if (!draft || n < min || n > max) return setBad(true)
    reset()
    if (n !== value) onCommit(n)
  }
  return (
    <span className="num-field">
      <label className={`field ${unit ? 'hours' : 'port'}`}>
        {before && <span className="pre" aria-hidden>{before}</span>}
        <input
          inputMode="numeric"
          value={draft ?? String(value ?? '')}
          aria-label={label}
          aria-invalid={bad || undefined}
          aria-describedby={bad ? id : undefined}
          disabled={disabled}
          spellCheck={false}
          onChange={(e) => {
            setDraft(e.target.value.replace(/\D/g, '').slice(0, 5))
            setBad(false)
          }}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === 'Enter') commit()
            if (e.key === 'Escape') reset()
          }}
        />
        {unit && <span aria-hidden>{unit}</span>}
      </label>
      {bad && (
        <small id={id} role="alert">
          {hint}
        </small>
      )}
    </span>
  )
}

function BypassField({ value, disabled, onCommit }: { value: string; disabled: boolean; onCommit: (v: string) => void }) {
  const [draft, setDraft] = useState<string | null>(null)
  return (
    <textarea
      className="bypass"
      rows={1}
      spellCheck={false}
      disabled={disabled}
      aria-label={t('Windows proxy exceptions')}
      value={draft ?? value.split(';').join('; ')}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft != null && draft.replace(/\s/g, '') !== value.replace(/\s/g, '')) onCommit(draft)
        setDraft(null)
      }}
    />
  )
}
const DEFAULT_PROBE = 'https://www.gstatic.com/generate_204'
/** Tiny pages that answer with an empty 204/200. If one is blocked, another usually isn't. */
const PROBES = [
  { id: 'google', get name() { return t('Google') }, host: 'gstatic.com', mark: google, url: DEFAULT_PROBE },
  { id: 'cloudflare', get name() { return t('Cloudflare') }, host: 'cp.cloudflare.com', mark: cloudflare, url: 'https://cp.cloudflare.com/generate_204' },
  { id: 'microsoft', get name() { return t('Microsoft') }, host: 'msftconnecttest.com', mark: microsoft, url: 'http://www.msftconnecttest.com/connecttest.txt' },
]

/** The page the delay test asks for, picked from a menu. The last choice is an address of your own. */
function ProbePicker({ url, own, disabled, onPick }: { url: string; own: boolean; disabled: boolean; onPick: (url: string | null) => void }) {
  const dark = useDark()
  const cur = own ? undefined : PROBES.find((p) => p.url === url)
  const mark = (src?: string) => (src ? <img className="probe-mark" src={src} alt="" /> : <span className="probe-mark"><Link2 size={18} aria-hidden /></span>)
  const name = cur?.name ?? t('Your own address')
  const host = cur?.host ?? (PROBES.some((p) => p.url === url) || !url ? t('Type any address') : probeHost(url))
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<button type="button" className="picker set-pick home" disabled={disabled} aria-label={`${t('Test address')}: ${name}`} />}>
        <span className="sw-cur">
          {mark(cur?.mark)}
          <span className="picker-cur">
            <b>{name}</b>
            <small dir="ltr">{host}</small>
          </span>
        </span>
        <ChevronDown size={16} aria-hidden />
      </DropdownMenuTrigger>
      <DropdownMenuContent className={`hy-menu who-menu${dark}`} align="end" sideOffset={8}>
        <DropdownMenuRadioGroup value={cur?.id ?? 'own'} onValueChange={(id) => onPick(PROBES.find((p) => p.id === id)?.url ?? null)}>
          {[...PROBES, { id: 'own', name: t('Your own address'), host: own ? host : t('Type any address'), mark: undefined }].map((p) => (
            <DropdownMenuRadioItem key={p.id} value={p.id} closeOnClick>
              {mark(p.mark)}
              <span>
                <b>{p.name}</b>
                <small>{p.host}</small>
              </span>
              {p.id === (cur?.id ?? 'own') && <Check size={18} aria-hidden />}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

/** A small drawing of the window in a theme. System shows half of each. */
function ThemePreview({ theme }: { theme: ThemePref }) {
  const win = (look: 'light' | 'dark') => (
    <span className={`tp-win ${look}`}>
      <i className="tp-side" />
      <i className="tp-main">
        <i />
        <i />
        <i />
      </i>
    </span>
  )
  return (
    <span className="tp" aria-hidden>
      {theme !== 'dark' && win('light')}
      {theme !== 'light' && win('dark')}
    </span>
  )
}

function ThemePicker() {
  const pref = useThemePref()
  const items: [ThemePref, string][] = [
    ['system', t('System')],
    ['light', t('Light')],
    ['dark', t('Dark')],
  ]
  return (
    <div className="tiles themes" role="radiogroup" aria-label={t('Theme')} onKeyDown={tileKeys}>
      {items.map(([id, label]) => (
        <button key={id} type="button" className={`tile theme-opt ${id}`} role="radio" aria-checked={pref === id} tabIndex={pref === id ? 0 : -1} onClick={() => setThemePref(id)}>
          <ThemePreview theme={id} />
          <span>{label}</span>
        </button>
      ))}
    </div>
  )
}

/** Arrow keys move between the options. Enter or Space picks one, since a mode reconnects. */
function tileKeys(e: KeyboardEvent<HTMLElement>) {
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key]
  if (!step) return
  e.preventDefault()
  const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('[role=radio]:enabled')]
  const side = e.key === 'ArrowRight' || e.key === 'ArrowLeft'
  const by = side && document.documentElement.dir === 'rtl' ? -step : step
  all[(all.indexOf(document.activeElement as HTMLButtonElement) + by + all.length) % all.length]?.focus()
}

/** Seconds, kept left-to-right inside Persian text. */
const secs = (v: number) => `\u2066${v} s\u2069`

function Slider({ label, value, min, max, display, onCommit, disabled }: { label: string; value: number; min: number; max: number; display: (v: number) => string; onCommit: (v: number) => void; disabled?: boolean }) {
  const [draft, setDraft] = useState<number | null>(null)
  const v = draft ?? value
  const share = (v - min) / (max - min)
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
        style={{ ['--at' as string]: `calc(2px + (100% - 4px) * ${share})` }}
        onChange={(e) => setDraft(Number(e.target.value))}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
      />
      <output>{display(v)}</output>
    </span>
  )
}

type Way = 'server' | 'own' | 'every'
const WAY: Record<Way, { Icon: typeof Lock; label: () => string }> = {
  server: { Icon: ShieldCheck, label: () => t('Over your server') },
  own: { Icon: Globe, label: () => t('Over your own internet') },
  every: { Icon: Route, label: () => t('Over every route') },
}

/** What stays on this computer, each beside the thing itself. */
function KeptHere({ traffic }: { traffic: PageCtx['traffic'] }) {
  const kept = [
    {
      name: t('Live speeds'),
      text: t('Live speeds are counted on this PC from Xray, which serves them only to this computer.'),
      show: (
        <span className="kept-speed">
          <span>
            <ArrowDown size={15} aria-hidden />
            {rate(traffic.now?.down_per_sec ?? 0)}
          </span>
          <span>
            <ArrowUp size={15} aria-hidden />
            {rate(traffic.now?.up_per_sec ?? 0)}
          </span>
        </span>
      ),
    },
    {
      name: t('Copied logs'),
      text: t('Copied logs hide IP addresses unless you turn that off.'),
      show: (
        <span className="kept-log" dir="ltr" aria-hidden>
          <s>203.0.113.7</s>
          <ArrowRight size={14} />
          <b>&lt;ip&gt;</b>
        </span>
      ),
    },
    {
      name: t('Backup files'),
      text: t("A backup file holds your servers' passwords in plain text. TunRay only writes it when you ask, and never sends it anywhere."),
      show: (
        <span className="kept-file" dir="ltr" aria-hidden>
          <FileJson size={20} />
          tunray-backup
          <i>JSON</i>
        </span>
      ),
    },
  ]
  return (
    <Group title={t('Stays on this PC')}>
      <Rows>
        {kept.map((k) => (
          <div key={k.name} className="srow kept">
            <span className="srow-t">
              <b>{k.name}</b>
              <small>{k.text}</small>
            </span>
            <span className="kept-show">{k.show}</span>
          </div>
        ))}
      </Rows>
    </Group>
  )
}

/** What TunRay sends, by when it happens, each with the way it goes. */
function PrivacyFacts() {
  const facts: [string, { Icon: typeof Lock; name: string; text: string; way: Way; page?: SettingsPage }[]][] = [
    [
      t('While you are connected'),
      [
        { Icon: HeartPulse, name: t('Connection check'), text: t('One small reachability check through your server every 30 seconds, only while connected.'), way: 'server' },
        { Icon: MapPin, name: t('Your new address'), text: t('After each connect, asks Cloudflare (1.1.1.1) through your server which IP address and country sites see.'), way: 'server' },
        { Icon: Languages, name: t('Website names'), text: t('In VPN mode, website names are looked up through your server: by Google DNS, or for OpenVPN by Google and Cloudflare DNS.'), way: 'server' },
      ],
    ],
    [
      t('On its own'),
      [
        { Icon: Unplug, name: t('Failed connections'), text: t("When a connection fails, one direct check to the test address and to 1.1.1.1, to tell whether your internet, your network or the server is the problem."), way: 'own' },
        { Icon: MapPin, name: t('Your country'), text: t('While a switching rule needs countries and no VPN is on, asks the same over your own internet to learn your country, again when the network changes and every 6 hours.'), way: 'own', page: 'switching' },
        { Icon: Cloud, name: 'WARP', text: t('If you have WARP servers, looks for a way through to Cloudflare on its own on a new network or when WARP stops working.'), way: 'own', page: 'connection' },
        { Icon: Rss, name: t('Subscriptions'), text: t('Subscriptions are updated over every route at once, so the provider can see your own IP address.'), way: 'every', page: 'subscriptions' },
        { Icon: RefreshCw, name: t('New versions'), text: t('Checks GitHub for a new version when you open TunRay and every 6 hours.'), way: 'own', page: 'about' },
      ],
    ],
    [
      t('When you run a test'),
      [
        { Icon: Zap, name: t('Real tests'), text: t('Real tests move about 100 KB through Cloudflare for each server that answers.'), way: 'server', page: 'testing' },
        { Icon: Gauge, name: t('Speed tests'), text: t('Speed tests download from Cloudflare, or the address you set under Testing, only when you run one.'), way: 'server', page: 'testing' },
      ],
    ],
  ]
  return facts.map(([title, list]) => (
    <Group key={title} title={title}>
      <Rows>
        {list.map(({ Icon, name, text, way, page }) => {
          const { Icon: WayIcon, label } = WAY[way]
          const row = (
            <>
              <Icon size={20} className="fact-i" aria-hidden />
              <span className="srow-t">
                <b>{name}</b>
                <small>{text}</small>
              </span>
              <span className={`way ${way}`}>
                <WayIcon size={14} aria-hidden />
                {label()}
              </span>
              {page ? <ChevronRight size={18} className="go" aria-hidden /> : <i className="go" />}
            </>
          )
          return page ? (
            <button key={name} type="button" className="srow fact flip" title={`${t('Change')}: ${PAGE_NAME[page]()}`} onClick={() => openSettingsAt(page)}>
              {row}
            </button>
          ) : (
            <div key={name} className="srow fact">
              {row}
            </div>
          )
        })}
      </Rows>
    </Group>
  ))
}

/** How long the page takes to reach a section and how it moves. The mark in the list uses the same, so both arrive together. */
type Glide = { duration: number; ease: [number, number, number, number] }
const SOFT: Glide['ease'] = [0.45, 0, 0.15, 1]
const ON: Glide['ease'] = [0.25, 0.5, 0.25, 1]
type Track = (id: SettingsPage, by?: Glide) => void

/** The list of sections. It keeps the current one itself, so scrolling redraws the list and not the page. */
function SectionList({ now, start, track }: { now: Record<SettingsPage, ReactNode>; start: SettingsPage; track: RefObject<Track> }) {
  const lang = useLang()
  const reduceMotion = useReduceMotion()
  const [{ here, by }, setAt] = useState<{ here: SettingsPage; by?: Glide }>({ here: start })
  useLayoutEffect(() => {
    track.current = (id, by) => setAt((was) => (was.here === id ? was : { here: id, by }))
  }, [track])
  // In a narrow window the sections are one row that scrolls sideways.
  const row = useRef<HTMLElement>(null)
  useEdges(row, lang)
  useEffect(() => {
    const el = row.current
    const cur = el?.querySelector<HTMLElement>('[aria-current]')
    if (el && cur && el.scrollWidth > el.clientWidth) {
      const left = cur.offsetLeft - (el.clientWidth - cur.offsetWidth) / 2
      if (reduceMotion) el.scrollLeft = left
      else {
        const run = animate(el.scrollLeft, left, { ...(by ?? { duration: 0.3, ease: SOFT }), onUpdate: (x) => (el.scrollLeft = x) })
        return () => run.stop()
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new section moves the row
  }, [here])
  return (
    <nav className="set-nav" ref={row} aria-label={t('Settings sections')}>
      {NAV.map(([id, Icon]) => (
        <button key={id} type="button" aria-current={here === id ? 'location' : undefined} onClick={() => openSettingsAt(id)}>
          {here === id && <motion.span layoutId="set-at" layoutDependency={here} className="at" transition={reduceMotion ? { duration: 0 } : (by ?? { type: 'spring', visualDuration: 0.3, bounce: 0 })} />}
          <Icon size={18} aria-hidden />
          <span className="nt">
            <b>{PAGE_NAME[id]()}</b>
            {now[id] && <small>{now[id]}</small>}
          </span>
        </button>
      ))}
    </nav>
  )
}

export default function Settings({ ctx }: { ctx: PageCtx }) {
  const lang = useLang()
  const reduceMotion = useReduceMotion()
  const theme = useThemePref()
  const { settings, save, reload } = useSettings(ctx)
  const [draft, setProbe] = useState<string | null>(null)
  const probe = draft ?? settings?.probe_url ?? ''
  const [speedDraft, setSpeedDraft] = useState<string | null>(null)
  const speedUrl = speedDraft ?? settings?.speed_url ?? SPEED_URL
  const at = useSettingsAt()
  const [savingReport, setSavingReport] = useState(false)
  const autoHours = settings?.sub_auto_hours ?? 12
  const presetHours = [0, 6, 12, 24].includes(autoHours)
  const [customOpen, setCustomOpen] = useState(false)
  const showCustom = customOpen || !presetHours
  const scroller = useRef<HTMLDivElement>(null)
  const mode = modeOf(ctx.snap?.conn)
  const otherVpn = ctx.snap?.conflicts?.find((c) => c.kind === 'vpn_adapter')
  const vpnMissing = ctx.snap?.conn.vpn_service === 'missing'
  // Leaving VPN mode would lift the kill switch's block, so the mode waits for a Disconnect.
  const blocked = ctx.snap?.conn.phase === 'off' && !!ctx.snap?.conn.blocked
  const core = ctx.snap?.core
  const disabled = !settings || ctx.engineDown
  const killUsable = mode === 'vpn' && !vpnMissing

  const track = useRef<Track>(() => {})
  // Where the page was sent. The list shows that section until the page is scrolled away from there.
  const sent = useRef<number | null>(null)
  const glide = useRef<{ stop: () => void } | null>(null)

  useEffect(() => {
    const root = scroller.current
    if (!root) return
    const pick = () => {
      lastTop = root.scrollTop
      if (sent.current != null) {
        if (glide.current || Math.abs(root.scrollTop - sent.current) < 2) return
        sent.current = null
      }
      const max = root.scrollHeight - root.clientHeight
      // The line that decides moves down over the last screen, so the short sections at the end get their turn too.
      const line = root.scrollTop + 120 + (root.clientHeight - 120) * Math.max(0, 1 - (max - root.scrollTop) / root.clientHeight)
      let now: SettingsPage = 'general'
      for (const [id] of NAV) {
        const el = root.querySelector<HTMLElement>(`#sec-${id}`)
        if (el && el.offsetTop - root.offsetTop <= line) now = id
      }
      track.current(now)
    }
    const take = () => {
      glide.current?.stop()
      glide.current = null
    }
    root.addEventListener('scroll', pick, { passive: true })
    for (const e of ['wheel', 'pointerdown', 'keydown'] as const) root.addEventListener(e, take, { passive: true })
    return () => {
      glide.current?.stop()
      root.removeEventListener('scroll', pick)
      for (const e of ['wheel', 'pointerdown', 'keydown'] as const) root.removeEventListener(e, take)
    }
  }, [])

  // Glides to the section or setting that was asked for, and marks a setting for a moment.
  useLayoutEffect(() => {
    const root = scroller.current
    if (!root) return
    const first = !root.dataset.ready
    root.dataset.ready = 'true'
    if (shown === at) {
      if (!first) return
      root.scrollTop = lastTop
      // At the top nothing scrolls, so nothing would correct the list.
      if (root.scrollTop === 0) track.current('general')
      return
    }
    shown = at
    const el = at.row ? root.querySelector<HTMLElement>(`#set-${at.row}`) : null
    const to = el ?? root.querySelector<HTMLElement>(`#sec-${at.page}`)
    if (!to) return
    const top = to.getBoundingClientRect().top - root.getBoundingClientRect().top + root.scrollTop
    const goal = Math.max(0, Math.min(root.scrollHeight - root.clientHeight, el ? top - (root.clientHeight - el.offsetHeight) / 2 : at.page === 'general' ? 0 : top - 20))
    // A second click during a glide carries on moving, where a start from rest would look like a stop.
    const by: Glide = { duration: Math.min(0.9, 0.45 + Math.abs(goal - root.scrollTop) / 12000), ease: glide.current ? ON : SOFT }
    glide.current?.stop()
    glide.current = null
    sent.current = goal
    track.current(at.page, by)
    if (first || reduceMotion) root.scrollTop = goal
    else glide.current = animate(root.scrollTop, goal, { ...by, onUpdate: (y) => (root.scrollTop = y), onComplete: () => (glide.current = null) })
    if (!el) return
    el.classList.add('found')
    const done = setTimeout(() => el.classList.remove('found'), 1600)
    return () => {
      clearTimeout(done)
      el.classList.remove('found')
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- turning motion on or off must not move the page
  }, [at])

  const setMode = async (m: 'ports' | 'system' | 'vpn') => {
    if (blocked && m !== 'vpn') return
    try {
      if (m === 'vpn') return void (await turnOnVpn(ctx.call, ctx.snap?.conn.phase === 'on' ? ctx.snap.conn.live_id : null))
      if ((ctx.snap?.conn.system_proxy ?? false) !== (m === 'system')) await ctx.call({ type: 'set_system_proxy', enabled: m === 'system' })
      if (ctx.snap?.conn.vpn_mode) await ctx.call({ type: 'set_vpn_mode', enabled: false })
    } catch {
      // the call already explained it
    }
  }
  const { autostart, traySpeed, loaded: prefsLoaded, setAutostartShown: setAuto, setTraySpeedShown } = useShellPrefs()
  const upd = useUpdates()
  const put = (patch: Partial<SettingsT>, done?: string) => settings && save({ ...settings, ...patch }, done)
  const subs = ctx.snap?.subs ?? []
  const ownProbe = !!settings && !PROBES.some((pr) => pr.url === settings.probe_url)

  // The number is how many of the three kinds of app the mode reaches.
  const modes: ['ports' | 'system' | 'vpn', typeof Plug, 1 | 2 | 3, string][] = [
    ['ports', Plug, 1, t('Only apps you point at the local ports. Windows settings stay as they are.')],
    ['system', Monitor, 2, t('Sets the Windows proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.')],
    [
      'vpn',
      ShieldCheck,
      3,
      otherVpn
        ? t("Every app, through a virtual adapter. {name} is on, and if its firewall or kill switch is on too, VPN mode won't start.", { name: otherVpn.name })
        : vpnMissing
          ? t('Every app, through a virtual adapter. Needs the TunRay service, which the installer adds.')
          : t('Every app, through a virtual adapter, including games and apps without proxy settings.'),
    ],
  ]

  const pages: Record<SettingsPage, () => ReactNode> = {
    general: () => (
      <>
        <Group title={t('Appearance')}>
          <Rows>
            <Row id="theme" title={t('Theme')} desc={t('System follows the light or dark setting in Windows.')} stack>
              <ThemePicker />
            </Row>
            <Row id="language" title={t('Language')} desc={t('Server names and engine messages stay as they are.')}>
              <Choice label={t('Language')} value={lang} onChange={setLang} items={LANGS.map((l) => ({ value: l.id, label: <span lang={l.id} dir={l.dir}>{l.name}</span> }))} />
            </Row>
            <Toggle id="motion" title={t('Reduce motion')} desc={t('Turns off the animations in the app. The Windows setting for animations is not used.')} checked={reduceMotion} onChange={setReduceMotion} />
          </Rows>
        </Group>
        <Group title={t('Startup and tray')}>
          <Rows>
            <Row id="launch" title={t('When the app opens')} desc={t('Connect by itself, or wait for you.')} help={t('Connect straight away, to the server you used last or the fastest one from the last test.')}>
              <Choice
                label={t('When the app opens')}
                value={settings?.connect_on_launch ?? 'off'}
                disabled={disabled}
                onChange={(v) => put({ connect_on_launch: v })}
                items={[
                  { value: 'off', label: t('Wait for me') },
                  { value: 'last', label: t('Last server') },
                  { value: 'fastest', label: t('Fastest') },
                ]}
              />
            </Row>
            {isTauri && (prefsLoaded ? autostart != null : true) && (
              <Toggle
                id="autostart"
                title={t('Start with Windows')}
                desc={t('Opens quietly in the tray when you sign in.')}
                checked={autostart ?? false}
                disabled={autostart == null}
                onChange={(v) =>
                  void setAutostart(v)
                    .then(() => setAuto(v))
                    .catch(() => toast.error(t("Couldn't change the Windows start-up setting"), { duration: ERROR_MS }))
                }
              />
            )}
            {isTauri && (prefsLoaded ? traySpeed != null : true) && (
              <Toggle
                id="tray-speed"
                title={t('Show speed in the tray tooltip')}
                desc={t('While connected, pointing at the tray icon shows the download and upload speed.')}
                checked={traySpeed ?? false}
                disabled={traySpeed == null}
                onChange={(v) =>
                  void setTraySpeed(v)
                    .then(() => setTraySpeedShown(v))
                    .catch(() => toast.error(t("Couldn't change the tray setting"), { duration: ERROR_MS }))
                }
              />
            )}
          </Rows>
          <p className="set-note">{t('Closing the window')}: {t('Quits TunRay and disconnects. Its engine, its service and every core it started stop with it.')}</p>
        </Group>
      </>
    ),

    connection: () => (
      <>
        <Group title={t('Who uses the connection')}>
          <div className="tiles" id="set-mode" role="radiogroup" aria-label={t('Who uses the connection')} onKeyDown={tileKeys}>
            {modes.map(([id, Icon, reach]) => (
              <button key={id} type="button" className="tile mode-opt" role="radio" tabIndex={mode === id ? 0 : -1} aria-checked={mode === id} disabled={ctx.engineDown || (blocked && mode !== id)} onClick={() => mode !== id && void setMode(id)}>
                <span className="mode-h">
                  <Icon size={20} aria-hidden />
                  <b>{MODE_LABEL[id]}</b>
                </span>
                <span className="mode-reach">
                  {[t('Apps you set up'), t('Browsers and most apps'), t('Games and everything else')].map((who, i) => (
                    <span key={who} className={i < reach ? undefined : 'no'}>
                      {i < reach ? <Check size={14} strokeWidth={2.5} aria-hidden /> : <Minus size={14} aria-hidden />}
                      {who}
                    </span>
                  ))}
                </span>
              </button>
            ))}
          </div>
          <p className="set-note">{blocked ? t('Disconnect first to change the mode.') : modes.find(([id]) => id === mode)?.[3]}</p>
          {mode !== 'vpn' && (otherVpn || vpnMissing) && <p className="set-note">{MODE_LABEL.vpn}: {modes[2][3]}</p>}
          <Rows>
            <Toggle
              id="openvpnmode"
              title={t('Open in VPN mode')}
              desc={t('TunRay picks VPN mode each time it opens. Off keeps the mode you used last.')}
              checked={settings?.open_in_vpn ?? true}
              disabled={disabled || vpnMissing}
              onChange={(v) => put({ open_in_vpn: v })}
            />
          </Rows>
        </Group>
        <Group title={t('Kill switch')}>
          <Rows>
            <Toggle
              id="killswitch"
              title={t('Block traffic if VPN mode drops')}
              desc={killUsable ? t('Nothing gets out until it reconnects or you disconnect.') : t('Works in VPN mode only. App ports and Whole PC never block traffic.')}
              help={t("Apps can only reach the internet through VPN mode. If it drops, traffic stays blocked until it reconnects or you disconnect. It can't be used while another VPN is connected.")}
              checked={settings?.kill_switch ?? false}
              disabled={disabled || !killUsable}
              onChange={(v) => put({ kill_switch: v }, v ? t('Kill switch is on') : t('Kill switch is off'))}
            />
            {killUsable && settings?.kill_switch && (
              <>
                <Toggle nested title={t('Let the local network through')} desc={t('Printers, shared folders and other devices on your network keep working while traffic is blocked.')} checked={settings.kill_switch_lan ?? true} disabled={disabled} onChange={(v) => put({ kill_switch_lan: v })} />
                <DirectTest ctx={ctx} killOn />
              </>
            )}
          </Rows>
        </Group>
        <Group title="WARP">
          <Rows>
            <Toggle
              id="warp"
              title={t('Keep WARP working on every network')}
              desc={t('Looks for a new way through when WARP stops working.')}
              help={t('When WARP stops working, TunRay looks for a new way through on its own and keeps your WARP servers set to what works on each network. On metered connections it only looks after WARP fails.')}
              checked={settings?.warp_scout ?? true}
              disabled={disabled}
              onChange={(v) => put({ warp_scout: v })}
            />
          </Rows>
        </Group>
      </>
    ),

    ports: () => (
      <>
        <Group>
          <div className="tiles">
            <div className="tile port-tile" id="set-socks">
              <b>{t('SOCKS5 port')}</b>
              <small>{t('For apps with a SOCKS proxy setting, like Telegram.')}</small>
              <NumberField before="127.0.0.1:" label={t('SOCKS5 port')} min={1024} max={65535} hint={t('Use a port from 1024 to 65535')} value={settings?.socks_port ?? 10880} disabled={disabled} onCommit={(v) => put({ socks_port: v }, t('Port saved'))} />
            </div>
            <div className="tile port-tile" id="set-http">
              <b>{t('HTTP port')}</b>
              <small>{t('For browsers, terminals and apps with an HTTP proxy setting.')}</small>
              <NumberField before="127.0.0.1:" label={t('HTTP port')} min={1024} max={65535} hint={t('Use a port from 1024 to 65535')} value={settings?.http_port ?? 10881} disabled={disabled} onCommit={(v) => put({ http_port: v }, t('Port saved'))} />
            </div>
          </div>
        </Group>
        <Group title={t('Who may use them')}>
          <Rows>
            <Toggle
              id="auth"
              title={t('Ask for a password')}
              desc={t('Apps need the username and password from the copied address.')}
              help={t('Apps need the username and password from the copied address, so nothing on this PC uses the connection without you knowing.')}
              checked={settings?.local_auth ?? true}
              disabled={disabled}
              onChange={(v) => put({ local_auth: v })}
            />
            <Toggle
              id="lan"
              title={t('Share with other devices')}
              desc={t('Phones and PCs on your network can use them through this PC.')}
              help={t('Phones and PCs on your network can use these ports through this PC. Windows may ask to allow it through the firewall.')}
              checked={settings?.allow_lan ?? false}
              disabled={disabled}
              onChange={(v) => put({ allow_lan: v })}
            />
          </Rows>
        </Group>
        <Group title={MODE_LABEL.system}>
          <Rows>
            <Row id="bypass" stack title={t('Windows proxy exceptions')} desc={t('Addresses that skip the proxy in Whole PC mode. Separate them with semicolons, and use * to match anything.')}>
              <BypassField value={settings?.bypass ?? ''} disabled={disabled} onCommit={(v) => put({ bypass: v }, t('Exceptions saved'))} />
            </Row>
          </Rows>
        </Group>
      </>
    ),

    switching: () => <Switching settings={settings} servers={ctx.snap?.servers ?? []} home={ctx.snap?.home_country ?? null} disabled={disabled} put={put} />,

    subscriptions: () => (
      <>
        <Subscriptions subs={subs} servers={ctx.snap?.servers ?? []} call={ctx.call} disabled={ctx.engineDown} onAdd={ctx.addServers} />
        <Group title={t('Updates')}>
          <Rows>
            <Row id="sub-hours" title={t('Update automatically')} desc={t('Checks in the background while the app runs.')}>
              <div className="auto-hours">
                <Choice
                  label={t('Update automatically')}
                  value={showCustom ? 'custom' : String(autoHours)}
                  disabled={disabled}
                  onChange={(v) => {
                    if (v === 'custom') {
                      setCustomOpen(true)
                      return
                    }
                    setCustomOpen(false)
                    put({ sub_auto_hours: Number(v) })
                  }}
                  items={[
                    { value: '0', label: t('Off') },
                    { value: '6', label: t('6 h') },
                    { value: '12', label: t('12 h') },
                    { value: '24', label: t('Daily') },
                    { value: 'custom', label: t('Custom') },
                  ]}
                />
                {showCustom && <NumberField label={t('Hours between updates')} value={autoHours || null} min={1} max={168} hint={t('Use a number from 1 to 168')} unit={t('hours')} disabled={disabled} onCommit={(h) => put({ sub_auto_hours: h })} />}
              </div>
            </Row>
            <Toggle
              title={t('Download through the connection')}
              desc={t('Also tries your server, for providers that are blocked where you are.')}
              help={t('While connected, also try your server, for providers that are blocked where you are. Every route is tried at once and the first answer wins, including around another VPN that is on.')}
              checked={settings?.sub_via_proxy ?? true}
              disabled={disabled}
              onChange={(v) => put({ sub_via_proxy: v })}
            />
          </Rows>
        </Group>
      </>
    ),

    testing: () => (
      <>
        <Group title={t('Delay test')}>
          <Rows>
            <Row id="at-once" title={t('Servers at once')} desc={t('Lower it if your network struggles during a big test.')}>
              <Slider label={t('Servers tested at once')} min={0} max={CONCURRENCY.length - 1} value={Math.max(0, CONCURRENCY.findIndex((c) => c >= (settings?.test_concurrency ?? 48)))} display={(i) => String(CONCURRENCY[i])} disabled={disabled} onCommit={(i) => put({ test_concurrency: CONCURRENCY[i] })} />
            </Row>
            <Row id="timeout" title={t('Give up after')} desc={t('How long a server has to answer before it counts as failed.')}>
              <Slider label={t('Timeout')} min={2} max={30} value={settings?.test_timeout_secs ?? 6} display={secs} disabled={disabled} onCommit={(v) => put({ test_timeout_secs: v })} />
            </Row>
            <Toggle
              title={t('Check that data flows')}
              desc={t('Catches servers that answer but carry no data.')}
              help={t('A real test also downloads 64 KB and uploads 32 KB through each server that answers, so one whose data stops after the first few packets shows as failed. Uses about 100 KB per working server.')}
              checked={settings?.check_flow ?? true}
              disabled={disabled}
              onChange={(v) => put({ check_flow: v })}
            />
            <Row id="probe" title={t('Test address')} desc={t('A tiny page fetched through each server to see if it answers. If one is blocked where you are, pick another.')}>
              <ProbePicker
                url={settings?.probe_url ?? ''}
                own={ownProbe || draft != null}
                disabled={disabled}
                onPick={(url) => {
                  if (!url) return setProbe(ownProbe ? probe : 'https://')
                  if (!settings) return
                  if (url === settings.probe_url) return setProbe(null)
                  void save({ ...settings, probe_url: url }, t('Testing through {name}', { name: PROBES.find((p) => p.url === url)!.name })).then((ok) => ok && setProbe(null))
                }}
              />
              {(draft != null || ownProbe) && (
                <form
                  className="probe-custom"
                  onSubmit={(e) => {
                    e.preventDefault()
                    if (settings && probe.trim() !== settings.probe_url) void save({ ...settings, probe_url: probe.trim() }, t('Test address saved')).then((ok) => ok && setProbe(null))
                  }}
                >
                  <label className="field grow">
                    <input aria-label={t('Custom test address')} value={probe} onChange={(e) => setProbe(e.target.value)} placeholder="https://example.com/generate_204" disabled={disabled} spellCheck={false} autoFocus={draft != null} />
                  </label>
                  <button className="btn primary" type="submit" disabled={disabled || !probe.trim() || probe.trim() === settings?.probe_url}>
                    {t('Save')}
                  </button>
                </form>
              )}
            </Row>
          </Rows>
        </Group>
        <Group title={t('Tests that run on their own')}>
          <Rows>
            <Toggle title={t('Test servers when they are added')} desc={t('The working ones rise to the top of the list.')} checked={settings?.test_after_import ?? true} disabled={disabled} onChange={(v) => put({ test_after_import: v })} />
            <Row
              id="retest"
              title={t('Retest in the background')}
              desc={t("While connected, checks the live server's group again.")}
              help={t("While connected, test the live server's group again on a schedule, at most 200 servers and 4 at a time, so the list stays current. It uses a little data each time.")}
            >
              <Choice
                label={t('Retest in the background')}
                value={String(settings?.retest_minutes ?? 0)}
                disabled={disabled}
                onChange={(v) => put({ retest_minutes: Number(v) })}
                items={[
                  { value: '0', label: t('Off') },
                  { value: '15', label: t('{n} min', { n: 15 }) },
                  { value: '30', label: t('{n} min', { n: 30 }) },
                  { value: '60', label: t('1 hour') },
                ]}
              />
            </Row>
            {!!settings?.retest_minutes && (
              <Toggle
                nested
                title={t('Move to a much faster server')}
                desc={t('Open connections may drop when it switches.')}
                help={t('After a background retest, switch when another server answered at least twice as fast and 150 ms sooner. Never within 10 minutes of the last connect or switch. Open connections may drop when it switches.')}
                checked={settings.switch_to_faster ?? false}
                disabled={disabled}
                onChange={(v) => put({ switch_to_faster: v })}
              />
            )}
            <Toggle
              title={t('Remove failed servers after a test')}
              desc={t('Skipped when none worked, so a dropped connection never empties your list.')}
              checked={settings?.remove_failed_after_test ?? false}
              disabled={disabled}
              onChange={(v) => put({ remove_failed_after_test: v })}
            />
          </Rows>
        </Group>
        <Group title={t('Speed test')}>
          <Rows>
            <Row id="speed-size" title={t('Speed test size')} desc={t('The most it downloads through each server. It counts against your data plan.')}>
              <Choice
                label={t('Speed test size')}
                value={String(settings?.speed_mb ?? 10)}
                disabled={disabled}
                onChange={(v) => put({ speed_mb: Number(v) })}
                items={[...new Set([...SPEED_MB, String(settings?.speed_mb ?? 10)])].sort((a, b) => Number(a) - Number(b)).map((v) => ({ value: v, label: t('{mb} MB', { mb: v }) }))}
              />
            </Row>
            <Row title={t('Speed test time limit')} desc={t('A slow server stops here, and its speed comes from what arrived.')}>
              <Slider label={t('Speed test time limit')} min={5} max={30} value={settings?.speed_secs ?? 10} display={secs} disabled={disabled} onCommit={(v) => put({ speed_secs: v })} />
            </Row>
            <Row stack title={t('Speed test address')} desc={t('Speed tests download from here, only when you run one. {bytes} in the address becomes the size. The default is Cloudflare.', { bytes: '{bytes}' })}>
              <form
                className="probe-custom"
                onSubmit={(e) => {
                  e.preventDefault()
                  if (settings && speedUrl.trim() !== settings.speed_url) void save({ ...settings, speed_url: speedUrl.trim() }).then((ok) => ok && setSpeedDraft(null))
                }}
              >
                <label className="field grow">
                  <input aria-label={t('Speed test address')} value={speedUrl} onChange={(e) => setSpeedDraft(e.target.value)} placeholder={SPEED_URL} disabled={disabled} spellCheck={false} />
                </label>
                {speedUrl.trim() !== (settings?.speed_url ?? SPEED_URL) && (
                  <button className="btn primary" type="submit" disabled={disabled || !speedUrl.trim()}>
                    {t('Save')}
                  </button>
                )}
                {settings && settings.speed_url !== SPEED_URL && (
                  <button className="btn ghost" type="button" disabled={disabled} onClick={() => void save({ ...settings, speed_url: SPEED_URL }).then((ok) => ok && setSpeedDraft(null))}>
                    {t('Use Cloudflare')}
                  </button>
                )}
              </form>
            </Row>
          </Rows>
        </Group>
      </>
    ),

    censorship: () => (
      <>
        <Group title={t('Automatic')}>
          <Rows>
            <Toggle
              id="splits"
              title={t('Find a split that works on its own')}
              desc={t('Tries a failed server again with each way past a filter, and keeps what works.')}
              help={t('When a TLS server fails a test, it is tried again with the split, with F&F and, on Windows 10 and 11, with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.')}
              checked={settings?.try_splits ?? true}
              disabled={disabled}
              onChange={(v) => put({ try_splits: v })}
            />
          </Rows>
        </Group>
        <Group title={t('For every server')}>
          <Rows>
            <Toggle
              id="fragment"
              title={t('Split the TLS hello')}
              desc={t('Sends the start of each connection in small pieces. It can slow connections down.')}
              help={t('Sends the start of each connection in small pieces, so a filter that reads the server name has a harder time. It helps only where server names are filtered, and it can slow connections down. Used for TLS and REALITY servers over TCP.')}
              checked={settings?.fragment ?? false}
              disabled={disabled}
              onChange={(v) => put({ fragment: v })}
            />
            {settings?.fragment && (
              <Row stack nested title={t('How to split')} desc={t('tlshello splits only the TLS hello. A range like 1-3 splits the first packets of any kind. Sizes and pauses are ranges, and each piece picks a value in between.')}>
                <FragmentFields value={settings.fragment_settings ?? FRAGMENT_PRESET} disabled={disabled} onSave={(f) => put({ fragment_settings: f }, t('Split saved'))} />
              </Row>
            )}
            <Toggle
              id="ff"
              title={t('Stronger split for Cloudflare servers')}
              desc={t('For servers behind Cloudflare that fail on some mobile networks. Also known as F&F.')}
              help={t("Try this when servers behind Cloudflare fail only on some mobile networks. It splits the start of each connection twice, in place of the split above, for TLS servers over TCP whose link sets no split of its own. Also known as F&F. A server that isn't behind Cloudflare may refuse it.")}
              checked={settings?.ff ?? false}
              disabled={disabled}
              onChange={(v) => put({ ff: v })}
            />
            <Row
              id="fingerprint"
              title={t('Default TLS fingerprint')}
              desc={t('The browser your TLS servers see TunRay as.')}
              help={t('The browser your TLS servers see TunRay as, for links that name none. Links that name one keep it. Xray default keeps what TunRay did before. No disguise is the easiest to spot.')}
            >
              <Picker className="set-pick" aria-label={t('Default TLS fingerprint')} value={settings?.default_fingerprint ?? ''} disabled={disabled} onChange={(v) => put({ default_fingerprint: v as SettingsT['default_fingerprint'] })} items={FINGERPRINTS.map((f) => ({ value: f.value, label: f.label }))} />
            </Row>
          </Rows>
          <p className="set-note">
            {t('Servers with their own certificate')}: {t("Links with insecure=1 no longer work, because Xray dropped that option. Right-click such a server and pick Trust certificate. TunRay then accepts that certificate and no other.")}
          </p>
        </Group>
      </>
    ),

    engine: () => (
      <>
        <Group>
          <Rows>
            <div className="srow engine">
              <StateGlyph state={core?.verified ? 'on' : 'off'} size={18} />
              <span className="srow-t">
                <b>{core ? `Xray ${core.version}` : t('Engine not reached')}</b>
                <small>{core ? (core.verified ? t('Matches the pinned SHA-256 hash') : core.error ? t('Failed the integrity check: {error}', { error: core.error }) : t('Failed the integrity check')) : t('Starting…')}</small>
              </span>
            </div>
            <Toggle
              id="mux"
              title={t('Multiplexing')}
              desc={t('Carries many connections over one, which can help on slow links.')}
              help={t('Carries many connections over one, which can help on slow links. Skipped for servers that don\'t allow it.')}
              checked={settings?.mux ?? false}
              disabled={disabled}
              onChange={(v) => put({ mux: v })}
            />
          </Rows>
        </Group>
        <Group title={t('Troubleshooting')}>
          <Rows>
            <Row id="log-level" title={t('Log detail')} desc={t('How much the engine writes to Logs.')}>
              <Choice
                label={t('Log detail')}
                value={settings?.log_level ?? 'warning'}
                disabled={disabled}
                onChange={(v) => put({ log_level: v })}
                items={[
                  { value: 'error', label: t('Errors') },
                  { value: 'warning', label: t('Warnings') },
                  { value: 'info', label: t('Everything') },
                  { value: 'debug', label: t('Debug') },
                ]}
              />
            </Row>
            <Row
              id="report"
              title={t('Diagnostics report')}
              desc={t('A file for whoever helps you, without server names, addresses or IDs.')}
              help={t('Versions, mode, the shape of each server and the recent log, saved to your Downloads folder. Server names, addresses, hostnames, IDs and IP addresses are removed, so it is safe to share.')}
            >
              <button
                className="btn ghost"
                disabled={ctx.engineDown || savingReport}
                onClick={async () => {
                  setSavingReport(true)
                  try {
                    const r = await ctx.call<{ path: string }>({ type: 'save_diagnostics' })
                    revealReport(r.path)
                    toast(t('Diagnostics saved'), { description: r.path.split(/[\\/]/).pop(), duration: 2400 })
                  } catch {
                    // the call already showed why
                  } finally {
                    setSavingReport(false)
                  }
                }}
              >
                <FileDown size={14} aria-hidden />
                {savingReport ? t('Saving…') : t('Save report')}
              </button>
            </Row>
          </Rows>
        </Group>
      </>
    ),

    privacy: () => (
      <>
        <div className="priv-lead">
          <i>
            <Lock size={22} aria-hidden />
          </i>
          <span>
            <b>{t('No analytics and no accounts.')}</b>
            <small>{t('Your servers, rules and activity stay on this computer.')}</small>
          </span>
        </div>
        <Group title={t('Backup')}>
          <BackupRows ctx={ctx} onRestored={() => void reload()} />
        </Group>
        <KeptHere traffic={ctx.traffic} />
        <PrivacyFacts />
      </>
    ),

    keyboard: () => (
      <>
        <GlobalShortcuts />
        <Group title={t('In the window')}>
          <KeyMap />
        </Group>
      </>
    ),

    about: () => (
      <>
        <div className="about-mark">
          <img src={logo} alt="" width={56} height={56} />
          <span>
            <b>TunRay</b>
            <small>{t('Version {v}', { v: upd?.current ?? __APP_VERSION__ })}</small>
          </span>
        </div>
        <div id="set-update">
          <UpdateCard />
        </div>
        <div className="donate" id="set-donate">
          <span className="donate-t">
            <b>{t('Support TunRay')}</b>
            <small>{t('If TunRay helps you, you can buy its developer a coffee.')}</small>
            <small>{t('The page opens in your browser.')}</small>
          </span>
          <button type="button" className="bmc" title="buymeacoffee.com/mahan.imanian" onClick={() => openLink('https://buymeacoffee.com/mahan.imanian')}>
            <img src={coffee} alt={t('Buy me a coffee')} width={196} height={55} />
          </button>
        </div>
        <Group>
          <Rows>
            <Row title={t('Created by')}>
              <button type="button" className="about-link" onClick={() => openLink('https://github.com/Mahan-Imanian')}>
                Mahan Imanian
                <ExternalLink size={14} aria-hidden />
              </button>
            </Row>
            <Row title={t('Licence')}>
              <span className="srow-v" dir="ltr">PolyForm Shield 1.0.0</span>
            </Row>
          </Rows>
        </Group>
        <p className="about-love">
          {t('Made with')} <Heart size={13} className="about-heart" aria-label={t('love')} /> {t('for everyone, everywhere')}
        </p>
      </>
    ),
  }
  const rules = settings?.switching
  // One value for each section, shown under its name in the list.
  const now: Record<SettingsPage, ReactNode> = {
    general: { system: t('System'), light: t('Light'), dark: t('Dark') }[theme],
    connection: MODE_LABEL[mode],
    ports: settings && (
      <span className="nt-two">
        <span>{settings.socks_port}</span> <span>{settings.http_port}</span>
      </span>
    ),
    switching: settings && (settings.auto_switch === false ? t('Off') : rules?.countries === 'same' ? t('Same country') : rules?.countries === 'only' ? (rules.country_list.length === 1 && countryName(rules.country_list[0])) || t('Only these') : t('Any country')),
    subscriptions: subs.length === 1 ? subs[0].name : subs.length ? t('{n} subscriptions', { n: subs.length }) : t('Not set'),
    testing: settings && t('{n} at once', { n: settings.test_concurrency }),
    censorship: settings && (settings.fragment || settings.ff ? t('For every server') : (settings.try_splits ?? true) ? t('Automatic') : t('Off')),
    engine: core ? `Xray ${core.version}` : t('Engine not reached'),
    privacy: t('On this PC'),
    keyboard: t('{n} shortcuts', { n: SHORTCUTS }),
    about: t('Version {v}', { v: upd?.current ?? __APP_VERSION__ }),
  }
  const lead: Partial<Record<SettingsPage, string>> = {
    ports: t('Where apps on this PC reach the connection. They stay the same when you switch servers.'),
    switching: t('Where TunRay may take your connection when it changes the server by itself. A server you pick yourself always connects.'),
    subscriptions: t('Provider links the app downloads again to keep your server list current.'),
    censorship: t('Ways to reach your servers on networks that filter them.'),
  }

  return (
    <div className="pg flat set">
      <div className="set-body">
        <div className="set-side">
          <h1>{t('Settings')}</h1>
          <SectionList now={now} start={at.page} track={track} />
        </div>
        <div className="set-scroll" ref={scroller}>
          <div className="set-col">
            {NAV.map(([id]) => (
              <section key={id} className="set-sec" id={`sec-${id}`} aria-labelledby={`sec-${id}-h`}>
                <header className="set-top">
                  <h2 id={`sec-${id}-h`}>{PAGE_NAME[id]()}</h2>
                  {lead[id] && <p>{lead[id]}</p>}
                </header>
                {pages[id]()}
              </section>
            ))}
          </div>
        </div>
      </div>
    </div>
  )
}
