// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react'
import { toast } from 'sonner'
import { ERROR_MS } from '../notify'
import { isTauri, openLink, revealReport, setAutostart, setTraySpeed } from '../backend'
import { UpdateCard } from '../UpdateUI'
import { useUpdates } from '../updates'
import { Archive, Cable, Check, Cpu, EyeOff, FileDown, Gauge, Heart, Info, Keyboard, Languages, LifeBuoy, Lock, Monitor, Plug, Route, Rss, ShieldCheck, SunMoon, Waypoints, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Choice, StateGlyph } from '../controls'
import { MODE_LABEL, modeOf, type PageCtx } from './common'
import { PageHead } from './ui'
import { Picker } from '../Picker'
import { useEdges } from '../useEdges'
import { useSettings, useShellPrefs } from './useSettings'
import { Subscriptions } from './Subscriptions'
import { Switching } from './Switching'
import { DirectTest } from './DirectTest'
import { GlobalShortcuts } from './Hotkeys'
import { BackupRows } from './Backup'
import logo from '../../assets/tunray.png'
import type { Fragment, Settings as SettingsT } from '../types'
import { LANGS, setLang, t, useLang } from '../i18n'
import { SYSTEM } from '../system'
import { turnOnVpn } from '../vpnService'
import { setReduceMotion, useReduceMotion } from '../motion'
import { setThemePref, useThemePref } from '../theme'

// Labels are getters so they follow the language picked after this module loads.
const SECTIONS = [
  { id: 'language', get label() { return t('Language') }, icon: Languages },
  { id: 'appearance', get label() { return t('Appearance') }, icon: SunMoon },
  { id: 'connection', get label() { return t('Connection') }, icon: Waypoints },
  { id: 'switching', get label() { return t('Automatic switching') }, icon: Route },
  { id: 'subscriptions', get label() { return t('Subscriptions') }, icon: Rss },
  { id: 'ports', get label() { return t('Local ports') }, icon: Cable },
  { id: 'testing', get label() { return t('Testing') }, icon: Gauge },
  { id: 'censorship', get label() { return t('Censorship') }, icon: EyeOff },
  { id: 'engine', get label() { return t('Engine') }, icon: Cpu },
  { id: 'backup', get label() { return t('Backup') }, icon: Archive },
  { id: 'privacy', get label() { return t('Privacy') }, icon: Lock },
  { id: 'keyboard', get label() { return t('Keyboard') }, icon: Keyboard },
  { id: 'help', get label() { return t('Help') }, icon: LifeBuoy },
  { id: 'about', get label() { return t('About') }, icon: Info },
] as const

const shortcuts = (): [string[], string][] => [
  [['Ctrl', 'K'], t('Search or run any command')],
  [['Ctrl', '1…6'], t('Switch pages')],
  [['Ctrl', 'F'], t('Search the list')],
  [['Ctrl', 'V'], t('Add servers from the clipboard')],
  [['Ctrl', 'U'], t('Update subscriptions')],
  [['Ctrl', 'T'], t('Test the selected servers')],
  [['Ctrl', 'A'], t('Select every server shown')],
  [['↑', '↓'], t('Move through servers')],
  [['Enter'], t('Connect to the selected server')],
  [['Ctrl', 'Enter'], t('Add what you pasted')],
  [['Esc'], t('Clear a search or close a dialog')],
]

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

const SWITCH_CLS = 'data-checked:bg-[var(--accent)]'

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
function NumberField({ label, value, min, max, hint, unit, disabled, onCommit }: { label: string; value: number | null; min: number; max: number; hint: string; unit?: string; disabled: boolean; onCommit: (v: number) => void }) {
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
      <span className={`field ${unit ? 'hours' : 'port'}`}>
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
      </span>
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
      rows={2}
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
  { id: 'google', get name() { return t('Google') }, host: 'gstatic.com', url: DEFAULT_PROBE },
  { id: 'cloudflare', get name() { return t('Cloudflare') }, host: 'cp.cloudflare.com', url: 'https://cp.cloudflare.com/generate_204' },
  { id: 'microsoft', get name() { return t('Microsoft') }, host: 'msftconnecttest.com', url: 'http://www.msftconnecttest.com/connecttest.txt' },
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

/** Arrow keys move between the mode tiles. Enter or Space picks one, since a pick reconnects. */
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
  const lang = useLang()
  const themePref = useThemePref()
  const reduceMotion = useReduceMotion()
  const { settings, save, reload } = useSettings(ctx)
  const [draft, setProbe] = useState<string | null>(null)
  const probe = draft ?? settings?.probe_url ?? ''
  const [speedDraft, setSpeedDraft] = useState<string | null>(null)
  const speedUrl = speedDraft ?? settings?.speed_url ?? SPEED_URL
  const [active, setActive] = useState<string>('language')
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

  useEffect(() => {
    const root = scroller.current
    if (!root) return
    // The current section is the last one whose heading has reached the top of the scroll area.
    const pick = () => {
      const edge = root.getBoundingClientRect().top + 48
      let current = 'language'
      root.querySelectorAll<HTMLElement>('[data-sec]').forEach((el) => {
        if (el.getBoundingClientRect().top <= edge) current = el.dataset.sec ?? current
      })
      if (root.scrollTop + root.clientHeight >= root.scrollHeight - 2) current = 'about'
      setActive(current)
    }
    root.addEventListener('scroll', pick, { passive: true })
    pick()
    return () => root.removeEventListener('scroll', pick)
  }, [])

  // In a narrow window the sections are one row that scrolls sideways.
  const chips = useRef<HTMLElement>(null)
  useEdges(chips, lang)
  useEffect(() => {
    const el = chips.current
    const at = el?.querySelector<HTMLElement>('[aria-current]')
    if (el && at && el.scrollWidth > el.clientWidth) el.scrollTo({ left: at.offsetLeft - el.offsetLeft - (el.clientWidth - at.offsetWidth) / 2, behavior: 'smooth' })
  }, [active])

  const go = (id: string) => {
    setActive(id)
    scroller.current?.querySelector(`#set-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }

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

  return (
    <div className="pg flat set">
      <PageHead title={t('Settings')} sub={t('Changes save as you make them')} />
      <div className="set-body">
        <nav className="set-nav" ref={chips} aria-label={t('Settings sections')}>
          {SECTIONS.map(({ id, label, icon: Icon }) => (
            <button key={id} aria-current={active === id ? 'true' : undefined} onClick={() => go(id)}>
              <Icon size={15} aria-hidden />
              {label}
            </button>
          ))}
        </nav>
        <div className="set-scroll" ref={scroller}>
          <div className="set-col">
            <Section id="language" title={t('Language')} desc={t('The language of the app. Server names and engine messages stay as they are.')}>
              <Choice label={t('Language')} value={lang} onChange={setLang} items={LANGS.map((l) => ({ value: l.id, label: <span lang={l.id} dir={l.dir}>{l.name}</span> }))} />
            </Section>

            <Section id="appearance" title={t('Appearance')} desc={t('How the app looks. System follows the light or dark setting in Windows.')}>
              <Choice
                label={t('Theme')}
                value={themePref}
                onChange={setThemePref}
                items={[
                  { value: 'system', label: t('System') },
                  { value: 'light', label: t('Light') },
                  { value: 'dark', label: t('Dark') },
                ]}
              />
              <div className="srows" style={{ marginTop: 12 }}>
                <label className="srow">
                  <span>
                    <b>{t('Reduce motion')}</b>
                    <small>{t('Turns off the animations in the app. The Windows setting for animations is not used.')}</small>
                  </span>
                  <Switch checked={reduceMotion} onCheckedChange={setReduceMotion} aria-label={t('Reduce motion')} className={SWITCH_CLS} />
                </label>
              </div>
            </Section>

            <Section id="connection" title={t('Connection')} desc={t('Who uses the connection once you connect.')}>
              <div className="tiles" role="radiogroup" aria-label={t('Who uses the connection')} onKeyDown={tileKeys}>
                <button className="tile" role="radio" tabIndex={mode === 'ports' ? 0 : -1} aria-checked={mode === 'ports'} disabled={ctx.engineDown || (blocked && mode !== 'ports')} onClick={() => mode !== 'ports' && void setMode('ports')}>
                  <span className="tile-ic">
                    <Plug size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.ports}</b>
                  <small>{t('Only apps you point at the local ports. Windows settings stay as they are.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <button className="tile" role="radio" tabIndex={mode === 'system' ? 0 : -1} aria-checked={mode === 'system'} disabled={ctx.engineDown || (blocked && mode !== 'system')} onClick={() => mode !== 'system' && void setMode('system')}>
                  <span className="tile-ic">
                    <Monitor size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.system}</b>
                  <small>{t('Sets the Windows proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <button className="tile" role="radio" tabIndex={mode === 'vpn' ? 0 : -1} aria-checked={mode === 'vpn'} disabled={ctx.engineDown || (blocked && mode !== 'vpn')} onClick={() => mode !== 'vpn' && void setMode('vpn')}>
                  <span className="tile-ic">
                    <ShieldCheck size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.vpn}</b>
                  <small>{otherVpn ? t("Every app, through a virtual adapter. {name} is on, and if its firewall or kill switch is on too, VPN mode won't start.", { name: otherVpn.name }) : vpnMissing ? t('Every app, through a virtual adapter. Needs the TunRay service, which the installer adds.') : t('Every app, through a virtual adapter, including games and apps without proxy settings.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
              </div>
              {blocked && <p className="set-note">{t('Disconnect first to change the mode.')}</p>}
              <div className="srows" style={{ marginTop: 12 }}>
                <label className="srow" id="set-killswitch">
                  <span>
                    <b>{t('Block traffic if VPN mode drops')}</b>
                    <small>{killUsable ? t("Apps can only reach the internet through VPN mode. If it drops, traffic stays blocked until it reconnects or you disconnect. It can't be used while another VPN is connected.") : t('Works in VPN mode only. App ports and Whole PC never block traffic.')}</small>
                  </span>
                  <Switch checked={settings?.kill_switch ?? false} disabled={disabled || !killUsable} onCheckedChange={(v) => put({ kill_switch: v }, v ? t('Kill switch is on') : t('Kill switch is off'))} aria-label={t('Block traffic if VPN mode drops')} className={SWITCH_CLS} />
                </label>
                <label className="srow nested" aria-disabled={disabled || !killUsable || !settings?.kill_switch || undefined}>
                  <span>
                    <b>{t('Let the local network through')}</b>
                    <small>{t('Printers, shared folders and other devices on your network keep working while traffic is blocked.')}</small>
                  </span>
                  <Switch checked={!!settings?.kill_switch && (settings.kill_switch_lan ?? true)} disabled={disabled || !killUsable || !settings?.kill_switch} onCheckedChange={(v) => put({ kill_switch_lan: v })} aria-label={t('Let the local network through')} className={SWITCH_CLS} />
                </label>
                <DirectTest ctx={ctx} killOn={killUsable && !!settings?.kill_switch} switchClass={SWITCH_CLS} />
                <label className="srow">
                  <span>
                    <b>{t('Keep WARP working on every network')}</b>
                    <small>{t('When WARP stops working, TunRay looks for a new way through on its own and keeps your WARP servers set to what works on each network. On metered connections it only looks after WARP fails.')}</small>
                  </span>
                  <Switch checked={settings?.warp_scout ?? true} disabled={disabled} onCheckedChange={(v) => put({ warp_scout: v })} aria-label={t('Keep WARP working on every network')} className={SWITCH_CLS} />
                </label>
                <div className="srow">
                  <span>
                    <b>{t('When the app opens')}</b>
                    <small>{t('Connect straight away, to the server you used last or the fastest one from the last test.')}</small>
                  </span>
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
                </div>
                {isTauri && (prefsLoaded ? autostart != null : true) && (
                  <label className="srow">
                    <span>
                      <b>{t('Start with Windows')}</b>
                      <small>{t('Opens quietly in the tray when you sign in.')}</small>
                    </span>
                    <Switch
                      checked={autostart ?? false}
                      disabled={autostart == null}
                      onCheckedChange={(v) =>
                        void setAutostart(v)
                          .then(() => setAuto(v))
                          .catch(() => toast.error(t("Couldn't change the Windows start-up setting"), { duration: ERROR_MS }))
                      }
                      aria-label={t('Start with Windows')}
                      className={SWITCH_CLS}
                    />
                  </label>
                )}
                {isTauri && (prefsLoaded ? traySpeed != null : true) && (
                  <label className="srow">
                    <span>
                      <b>{t('Show speed in the tray tooltip')}</b>
                      <small>{t('While connected, pointing at the tray icon shows the download and upload speed.')}</small>
                    </span>
                    <Switch
                      checked={traySpeed ?? false}
                      disabled={traySpeed == null}
                      onCheckedChange={(v) =>
                        void setTraySpeed(v)
                          .then(() => setTraySpeedShown(v))
                          .catch(() => toast.error(t("Couldn't change the tray setting"), { duration: ERROR_MS }))
                      }
                      aria-label={t('Show speed in the tray tooltip')}
                      className={SWITCH_CLS}
                    />
                  </label>
                )}
                <div className="srow col">
                  <span>
                    <b>{t('Windows proxy exceptions')}</b>
                    <small>{t('Addresses that skip the proxy in Whole PC mode. Separate them with semicolons, and use * to match anything.')}</small>
                  </span>
                  <BypassField value={settings?.bypass ?? ''} disabled={disabled} onCommit={(v) => put({ bypass: v }, t('Exceptions saved'))} />
                </div>
              </div>
            </Section>

            <Section id="switching" title={t('Automatic switching')} desc={t('Where TunRay may take your connection when it changes the server by itself. A server you pick yourself always connects.')}>
              <Switching settings={settings} servers={ctx.snap?.servers ?? []} home={ctx.snap?.home_country ?? null} disabled={disabled} put={put} switchClass={SWITCH_CLS} />
            </Section>

            <Section id="subscriptions" title={t('Subscriptions')} desc={t('Provider links the app downloads again to keep your server list current.')}>
              <Subscriptions subs={subs} servers={ctx.snap?.servers ?? []} call={ctx.call} disabled={ctx.engineDown} onAdd={ctx.addServers} />
              <div className="srows" style={{ marginTop: 8 }}>
                <div className="srow">
                  <span>
                    <b>{t('Update automatically')}</b>
                    <small>{t('Checks in the background while the app runs.')}</small>
                  </span>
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
                    {showCustom && (
                      <NumberField label={t('Hours between updates')} value={autoHours || null} min={1} max={168} hint={t('Use a number from 1 to 168')} unit={t('hours')} disabled={disabled} onCommit={(h) => put({ sub_auto_hours: h })} />
                    )}
                  </div>
                </div>
                <label className="srow">
                  <span>
                    <b>{t('Download through the connection')}</b>
                    <small>{t('While connected, also try your server, for providers that are blocked where you are. Every route is tried at once and the first answer wins, including around another VPN that is on.')}</small>
                  </span>
                  <Switch checked={settings?.sub_via_proxy ?? true} disabled={disabled} onCheckedChange={(v) => put({ sub_via_proxy: v })} aria-label={t('Download through the connection')} className={SWITCH_CLS} />
                </label>
              </div>
            </Section>

            <Section id="ports" title={t('Local ports')} desc={t('Where apps on this PC reach the connection. They stay the same when you switch servers.')}>
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>{t('SOCKS5 port')}</b>
                    <small>{t('For apps with a SOCKS proxy setting, like Telegram.')}</small>
                  </span>
                  <NumberField label={t('SOCKS5 port')} min={1024} max={65535} hint={t('Use a port from 1024 to 65535')} value={settings?.socks_port ?? 10880} disabled={disabled} onCommit={(v) => put({ socks_port: v }, t('Port saved'))} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('HTTP port')}</b>
                    <small>{t('For browsers, terminals and apps with an HTTP proxy setting.')}</small>
                  </span>
                  <NumberField label={t('HTTP port')} min={1024} max={65535} hint={t('Use a port from 1024 to 65535')} value={settings?.http_port ?? 10881} disabled={disabled} onCommit={(v) => put({ http_port: v }, t('Port saved'))} />
                </div>
                <label className="srow">
                  <span>
                    <b>{t('Ask for a password')}</b>
                    <small>{t('Apps need the username and password from the copied address, so nothing on this PC uses the connection without you knowing.')}</small>
                  </span>
                  <Switch checked={settings?.local_auth ?? true} disabled={disabled} onCheckedChange={(v) => put({ local_auth: v })} aria-label={t('Ask for a password')} className={SWITCH_CLS} />
                </label>
                <label className="srow">
                  <span>
                    <b>{t('Share with other devices')}</b>
                    <small>{t('Phones and PCs on your network can use these ports through this PC. Windows may ask to allow it through the firewall.')}</small>
                  </span>
                  <Switch checked={settings?.allow_lan ?? false} disabled={disabled} onCheckedChange={(v) => put({ allow_lan: v })} aria-label={t('Share with other devices')} className={SWITCH_CLS} />
                </label>
              </div>
            </Section>

            <Section id="testing" title={t('Testing')} desc={t('How delay and speed tests run through each server.')}>
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>{t('Servers at once')}</b>
                    <small>{t('Lower it if your network struggles during a big test.')}</small>
                  </span>
                  <Slider label={t('Servers tested at once')} min={0} max={CONCURRENCY.length - 1} value={Math.max(0, CONCURRENCY.findIndex((c) => c >= (settings?.test_concurrency ?? 16)))} display={(i) => String(CONCURRENCY[i])} disabled={disabled} onCommit={(i) => settings && save({ ...settings, test_concurrency: CONCURRENCY[i] })} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Give up after')}</b>
                    <small>{t('How long a server has to answer before it counts as failed.')}</small>
                  </span>
                  <Slider label={t('Timeout')} min={2} max={30} value={settings?.test_timeout_secs ?? 6} display={secs} disabled={disabled} onCommit={(v) => settings && save({ ...settings, test_timeout_secs: v })} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Test servers when they are added')}</b>
                    <small>{t('New servers from a link, QR code, subscription or another app are tested straight away, so the working ones rise to the top.')}</small>
                  </span>
                  <Switch checked={settings?.test_after_import ?? true} disabled={disabled} onCheckedChange={(v) => put({ test_after_import: v })} aria-label={t('Test servers when they are added')} className={SWITCH_CLS} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Retest in the background')}</b>
                    <small>{t("While connected, test the live server's group again on a schedule, at most 200 servers and 4 at a time, so the list stays current. It uses a little data each time.")}</small>
                  </span>
                  <Choice
                    label={t('Retest in the background')}
                    value={String(settings?.retest_minutes ?? 0)}
                    disabled={disabled}
                    onChange={(v) => put({ retest_minutes: Number(v) })}
                    items={[
                      { value: '0', label: t('Off') },
                      { value: '15', label: t('Every {n} min', { n: 15 }) },
                      { value: '30', label: t('Every {n} min', { n: 30 }) },
                      { value: '60', label: t('Every hour') },
                    ]}
                  />
                </div>
                <label className="srow nested">
                  <span>
                    <b>{t('Move to a much faster server')}</b>
                    <small>{t('After a background retest, switch when another server answered at least twice as fast and 150 ms sooner. Never within 10 minutes of the last connect or switch. Open connections may drop when it switches.')}</small>
                  </span>
                  <Switch
                    checked={settings?.switch_to_faster ?? false}
                    disabled={disabled || !settings?.retest_minutes}
                    onCheckedChange={(v) => put({ switch_to_faster: v })}
                    aria-label={t('Move to a much faster server')}
                    className={SWITCH_CLS}
                  />
                </label>
                <label className="srow">
                  <span>
                    <b>{t('Check that data flows')}</b>
                    <small>{t('A real test also downloads 64 KB and uploads 32 KB through each server that answers, so one whose data stops after the first few packets shows as failed. Uses about 100 KB per working server.')}</small>
                  </span>
                  <Switch checked={settings?.check_flow ?? true} disabled={disabled} onCheckedChange={(v) => put({ check_flow: v })} aria-label={t('Check that data flows')} className={SWITCH_CLS} />
                </label>
                <div className="srow">
                  <span>
                    <b>{t('Remove failed servers after a test')}</b>
                    <small>{t('Once a full test finishes, servers that failed are removed. Skipped when none worked, so a dropped connection never empties your list.')}</small>
                  </span>
                  <Switch checked={settings?.remove_failed_after_test ?? false} disabled={disabled} onCheckedChange={(v) => put({ remove_failed_after_test: v })} aria-label={t('Remove failed servers after a test')} className={SWITCH_CLS} />
                </div>
                <div className="srow col">
                  <span>
                    <b>{t('Test address')}</b>
                    <small>{t('A tiny page fetched through each server to see if it answers. If one is blocked where you are, pick another.')}</small>
                  </span>
                  <div className="probes" role="radiogroup" aria-label={t('Test address')}>
                    {PROBES.map((pr) => {
                      const on = draft == null && settings?.probe_url === pr.url
                      return (
                        <button key={pr.id} className="probe-opt" role="radio" aria-checked={on} disabled={disabled} onClick={() => settings && !on && save({ ...settings, probe_url: pr.url }, t('Testing through {name}', { name: pr.name })).then((ok) => ok && setProbe(null))}>
                          <b>{pr.name}</b>
                          <small>{pr.host}</small>
                        </button>
                      )
                    })}
                    <button className="probe-opt" role="radio" aria-checked={!!settings && !PROBES.some((pr) => pr.url === settings.probe_url) || draft != null} disabled={disabled} onClick={() => setProbe(probe || 'https://')}>
                      <b>{t('Custom')}</b>
                      <small>{settings && !PROBES.some((pr) => pr.url === settings.probe_url) ? probeHost(settings.probe_url) : t('your own address')}</small>
                    </button>
                  </div>
                  {(draft != null || (settings && !PROBES.some((pr) => pr.url === settings.probe_url))) && (
                    <form
                      className="probe-custom"
                      onSubmit={(e) => {
                        e.preventDefault()
                        if (settings && probe.trim() !== settings.probe_url) void save({ ...settings, probe_url: probe.trim() }, t('Test address saved')).then((ok) => ok && setProbe(null))
                      }}
                    >
                      <label className="field grow labeled">
                        <span className="fl">{t('Custom test address')}</span>
                        <input value={probe} onChange={(e) => setProbe(e.target.value)} placeholder="https://example.com/generate_204" disabled={disabled} spellCheck={false} autoFocus={draft != null} />
                      </label>
                      <button className="btn primary" type="submit" disabled={disabled || !probe.trim() || probe.trim() === settings?.probe_url}>
                        {t('Save')}
                      </button>
                    </form>
                  )}
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Speed test size')}</b>
                    <small>{t('The most a speed test downloads through each server. It counts against your data plan.')}</small>
                  </span>
                  <Choice
                    label={t('Speed test size')}
                    value={String(settings?.speed_mb ?? 10)}
                    disabled={disabled}
                    onChange={(v) => put({ speed_mb: Number(v) })}
                    items={[...new Set([...SPEED_MB, String(settings?.speed_mb ?? 10)])].sort((a, b) => Number(a) - Number(b)).map((v) => ({ value: v, label: t('{mb} MB', { mb: v }) }))}
                  />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Speed test time limit')}</b>
                    <small>{t('A slow server stops here, and its speed comes from what arrived.')}</small>
                  </span>
                  <Slider label={t('Speed test time limit')} min={5} max={30} value={settings?.speed_secs ?? 10} display={secs} disabled={disabled} onCommit={(v) => settings && save({ ...settings, speed_secs: v })} />
                </div>
                <div className="srow col">
                  <span>
                    <b>{t('Speed test address')}</b>
                    <small>{t('Speed tests download from here, only when you run one. {bytes} in the address becomes the size. The default is Cloudflare.', { bytes: '{bytes}' })}</small>
                  </span>
                  <form
                    className="probe-custom"
                    onSubmit={(e) => {
                      e.preventDefault()
                      if (settings && speedUrl.trim() !== settings.speed_url) void save({ ...settings, speed_url: speedUrl.trim() }).then((ok) => ok && setSpeedDraft(null))
                    }}
                  >
                    <label className="field grow labeled">
                      <span className="fl">{t('Speed test address')}</span>
                      <input value={speedUrl} onChange={(e) => setSpeedDraft(e.target.value)} placeholder={SPEED_URL} disabled={disabled} spellCheck={false} />
                    </label>
                    <button className="btn primary" type="submit" disabled={disabled || !speedUrl.trim() || speedUrl.trim() === settings?.speed_url}>
                      {t('Save')}
                    </button>
                    {settings && settings.speed_url !== SPEED_URL && (
                      <button className="btn ghost" type="button" disabled={disabled} onClick={() => void save({ ...settings, speed_url: SPEED_URL }).then((ok) => ok && setSpeedDraft(null))}>
                        {t('Use Cloudflare')}
                      </button>
                    )}
                  </form>
                </div>
              </div>
            </Section>

            <Section id="censorship" title={t('Censorship')} desc={t('Ways to reach your servers on networks that filter them. Leave them off unless servers fail only on such a network.')}>
              <div className="srows">
                <label className="srow">
                  <span>
                    <b>{t('Split the TLS hello')}</b>
                    <small>{t('Sends the start of each connection in small pieces, so a filter that reads the server name has a harder time. It helps only where server names are filtered, and it can slow connections down. Used for TLS and REALITY servers over TCP.')}</small>
                  </span>
                  <Switch checked={settings?.fragment ?? false} disabled={disabled} onCheckedChange={(v) => put({ fragment: v })} aria-label={t('Split the TLS hello')} className={SWITCH_CLS} />
                </label>
                {settings?.fragment && (
                  <div className="srow col">
                    <span>
                      <b>{t('How to split')}</b>
                      <small>{t('tlshello splits only the TLS hello. A range like 1-3 splits the first packets of any kind. Sizes and pauses are ranges, and each piece picks a value in between.')}</small>
                    </span>
                    <FragmentFields value={settings.fragment_settings ?? FRAGMENT_PRESET} disabled={disabled} onSave={(f) => put({ fragment_settings: f }, t('Split saved'))} />
                  </div>
                )}
                <label className="srow">
                  <span>
                    <b>{t('Stronger split for Cloudflare servers')}</b>
                    <small>{t("Try this when servers behind Cloudflare fail only on some mobile networks. It splits the start of each connection twice, in place of the split above, for TLS servers over TCP whose link sets no split of its own. Also known as F&F. A server that isn't behind Cloudflare may refuse it.")}</small>
                  </span>
                  <Switch checked={settings?.ff ?? false} disabled={disabled} onCheckedChange={(v) => put({ ff: v })} aria-label={t('Stronger split for Cloudflare servers')} className={SWITCH_CLS} />
                </label>
                <label className="srow">
                  <span>
                    <b>{t('Find a split that works on its own')}</b>
                    <small>{t('When a TLS server fails a test, it is tried again with the split, with F&F and, on Windows 10 and 11, with a decoy that shows the network an allowed site first. What works is kept for that server on this network and used when it connects. Servers whose link sets its own split are left as they are.')}</small>
                  </span>
                  <Switch checked={settings?.try_splits ?? true} disabled={disabled} onCheckedChange={(v) => put({ try_splits: v })} aria-label={t('Find a split that works on its own')} className={SWITCH_CLS} />
                </label>
                <div className="srow">
                  <span>
                    <b>{t('Default TLS fingerprint')}</b>
                    <small>{t('The browser your TLS servers see TunRay as, for links that name none. Links that name one keep it. Xray default keeps what TunRay did before. No disguise is the easiest to spot.')}</small>
                  </span>
                  <Picker className="set-pick" aria-label={t('Default TLS fingerprint')} value={settings?.default_fingerprint ?? ''} disabled={disabled} onChange={(v) => put({ default_fingerprint: v as SettingsT['default_fingerprint'] })} items={FINGERPRINTS.map((f) => ({ value: f.value, label: f.label }))} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Servers with their own certificate')}</b>
                    <small>{t("Links with insecure=1 no longer work, because Xray dropped that option. Right-click such a server and pick Trust certificate. TunRay then accepts that certificate and no other.")}</small>
                  </span>
                </div>
              </div>
            </Section>

            <Section id="engine" title={t('Engine')} desc={t('The core that carries your traffic, checked before every start.')}>
              <div className="engine">
                <StateGlyph state={core?.verified ? 'on' : 'off'} size={16} />
                <span>
                  <b>{core ? `Xray ${core.version}` : t('Engine not reached')}</b>
                  <small>{core ? (core.verified ? t('Matches the pinned SHA-256 hash') : core.error ? t('Failed the integrity check: {error}', { error: core.error }) : t('Failed the integrity check')) : t('Starting…')}</small>
                </span>
              </div>
              <div className="srows">
                <label className="srow">
                  <span>
                    <b>{t('Multiplexing')}</b>
                    <small>{t('Carries many connections over one, which can help on slow links. Skipped for servers that don\'t allow it.')}</small>
                  </span>
                  <Switch checked={settings?.mux ?? false} disabled={disabled} onCheckedChange={(v) => put({ mux: v })} aria-label={t('Multiplexing')} className={SWITCH_CLS} />
                </label>
                <div className="srow">
                  <span>
                    <b>{t('Log detail')}</b>
                    <small>{t('How much the engine writes to Logs.')}</small>
                  </span>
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
                </div>
                <div className="srow">
                  <span>
                    <b>{t('Closing the window')}</b>
                    <small>{t('Quits TunRay and disconnects. Its engine, its service and every core it started stop with it.')}</small>
                  </span>
                </div>
              </div>
            </Section>

            <Section id="backup" title={t('Backup')} desc={t('Move your setup to another PC, or bring it back after a reset.')}>
              <BackupRows ctx={ctx} onRestored={() => void reload()} />
            </Section>

            <Section id="privacy" title={t('Privacy')} desc={t('What the app does on its own, in plain words.')}>
              <ul className="checks">
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Your servers, rules and activity stay on this computer.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('One small reachability check through your server every 30 seconds, only while connected.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t("When a connection fails, one direct check to the test address and to 1.1.1.1, to tell whether your internet, your network or the server is the problem.")}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('After each connect, asks Cloudflare (1.1.1.1) through your server which IP address and country sites see.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('While a switching rule needs countries and no VPN is on, asks the same over your own internet to learn your country, again when the network changes and every 6 hours.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Real tests move about 100 KB through Cloudflare for each server that answers. You can turn this off under Testing.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('If you have WARP servers, looks for a way through to Cloudflare on its own on a new network or when WARP stops working. You can turn this off under Connection.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Speed tests download from Cloudflare, or the address you set under Testing, only when you run one.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Live speeds are counted on this PC from Xray, which serves them only to this computer.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Copied logs hide IP addresses unless you turn that off.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t("A backup file holds your servers' passwords in plain text. TunRay only writes it when you ask, and never sends it anywhere.")}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Checks GitHub for a new version when you open TunRay and every 6 hours. You can turn this off under About.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('Subscriptions are updated over every route at once, so the provider can see your own IP address.')}</span>
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  <span>{t('In VPN mode, website names are looked up through your server: by Google DNS, or for OpenVPN by Google and Cloudflare DNS.')}</span>
                </li>
                <li className="no">
                  <X size={14} aria-hidden />
                  <span>{t('No analytics and no accounts.')}</span>
                </li>
              </ul>
            </Section>

            <Section id="keyboard" title={t('Keyboard')} desc={t('Everything you can do with the mouse also works from the keyboard.')}>
              <GlobalShortcuts />
              <h3 className="keys-h">{t('In the window')}</h3>
              <dl className="keys">
                {shortcuts().map(([keys, what]) => (
                  <div key={what}>
                    <dt>
                      {keys.map((k) => (
                        <kbd key={k}>{k === 'Ctrl' && SYSTEM === 'macos' ? '⌘' : k}</kbd>
                      ))}
                    </dt>
                    <dd>{what}</dd>
                  </div>
                ))}
              </dl>
            </Section>

            <Section id="help" title={t('Help')} desc={t('When something goes wrong, a report helps whoever you ask to look at it.')}>
              <div className="srows">
                <div className="srow">
                  <span>
                    <b>{t('Diagnostics report')}</b>
                    <small>{t('Versions, mode, the shape of each server and the recent log, saved to your Downloads folder. Server names, addresses, hostnames, IDs and IP addresses are removed, so it is safe to share.')}</small>
                  </span>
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
                </div>
              </div>
            </Section>

            <Section id="about" title={t('About')} desc={t('A desktop client for your own Xray and OpenVPN servers.')}>
              <div className="about-mark">
                <img src={logo} alt="" width={52} height={52} />
                <span>
                  <b>TunRay</b>
                  <small>{t('Version {v}', { v: upd?.current ?? __APP_VERSION__ })} · PolyForm Shield 1.0.0</small>
                </span>
              </div>
              <div className="about-credit">
                <span>
                  {t('Created by')}{' '}
                  <button type="button" className="about-link" onClick={() => openLink('https://github.com/Mahan-Imanian')}>
                    Mahan Imanian
                  </button>
                </span>
                <span className="about-love">
                  {t('Made with')} <Heart size={13} className="about-heart" aria-label={t('love')} /> {t('for everyone, everywhere')}
                </span>
              </div>
              <UpdateCard />
            </Section>
          </div>
        </div>
      </div>
    </div>
  )
}
