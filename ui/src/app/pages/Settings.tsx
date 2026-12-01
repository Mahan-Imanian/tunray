import { useEffect, useRef, useState, type ReactNode } from 'react'
import { toast } from 'sonner'
import { getAutostart, openUpdate, revealReport, setAutostart, updates, type UpdateState } from '../backend'
import { Cable, Check, Cpu, FileDown, Gauge, Info, Keyboard, Languages, LifeBuoy, Lock, Monitor, Plug, Rss, ShieldCheck, Waypoints, X } from 'lucide-react'
import { Switch } from '@/components/ui/switch'
import { Choice, StateGlyph } from '../controls'
import { MODE_LABEL, modeOf, type PageCtx } from './common'
import { PageHead } from './ui'
import { useSettings } from './useSettings'
import { Subscriptions } from './Subscriptions'
import logo from '../../assets/tunray.png'
import type { Settings as SettingsT } from '../types'
import { LANGS, setLang, t, useLang } from '../i18n'

// Labels are getters so they follow the language picked after this module loads.
const SECTIONS = [
  { id: 'language', get label() { return t('Language') }, icon: Languages },
  { id: 'connection', get label() { return t('Connection') }, icon: Waypoints },
  { id: 'subscriptions', get label() { return t('Subscriptions') }, icon: Rss },
  { id: 'ports', get label() { return t('Local ports') }, icon: Cable },
  { id: 'testing', get label() { return t('Testing') }, icon: Gauge },
  { id: 'engine', get label() { return t('Engine') }, icon: Cpu },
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
const probeHost = (u: string) => {
  try {
    return new URL(u).host || u
  } catch {
    return u
  }
}

const SWITCH_CLS = 'data-checked:bg-[var(--accent)] data-unchecked:bg-[#6b6b72] dark:data-unchecked:bg-[#6b6b72]'

function PortField({ label, value, disabled, onCommit }: { label: string; value: number; disabled: boolean; onCommit: (v: number) => void }) {
  const [draft, setDraft] = useState<string | null>(null)
  const commit = () => {
    if (draft == null) return
    const n = Number(draft)
    setDraft(null)
    if (Number.isInteger(n) && n >= 1024 && n <= 65535 && n !== value) onCommit(n)
  }
  return (
    <span className="field port">
      <input inputMode="numeric" value={draft ?? String(value)} aria-label={label} disabled={disabled} spellCheck={false} onChange={(e) => setDraft(e.target.value.replace(/\D/g, '').slice(0, 5))} onBlur={commit} onKeyDown={(e) => e.key === 'Enter' && commit()} />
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
/** Well-known tiny pages that answer with an empty 204/200; if one is blocked, another usually isn't. */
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
  const { settings, save, saving } = useSettings(ctx)
  const [draft, setProbe] = useState<string | null>(null)
  const probe = draft ?? settings?.probe_url ?? ''
  const [active, setActive] = useState<string>('language')
  const [savingReport, setSavingReport] = useState(false)
  const autoHours = settings?.sub_auto_hours ?? 12
  const presetHours = [0, 6, 12, 24].includes(autoHours)
  const [customOpen, setCustomOpen] = useState(false)
  const [hoursDraft, setHoursDraft] = useState<string | null>(null)
  const showCustom = customOpen || !presetHours
  const commitHours = () => {
    if (hoursDraft == null) return
    const h = Math.round(Number(hoursDraft))
    setHoursDraft(null)
    if (Number.isFinite(h) && h >= 1 && h <= 168 && h !== autoHours) put({ sub_auto_hours: h })
  }
  const scroller = useRef<HTMLDivElement>(null)
  const mode = modeOf(ctx.snap?.conn)
  const vpnBlock = ctx.snap?.conflicts?.find((c) => c.blocks_tun)
  const vpnMissing = ctx.snap?.conn.vpn_service === 'missing'
  const core = ctx.snap?.core
  const disabled = !settings || saving || ctx.engineDown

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

  const go = (id: string) => {
    setActive(id)
    scroller.current?.querySelector(`#set-${id}`)?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  }

  const setMode = async (m: 'ports' | 'system' | 'vpn') => {
    try {
      if (m === 'vpn') return void (await ctx.call({ type: 'set_vpn_mode', enabled: true }))
      if ((ctx.snap?.conn.system_proxy ?? false) !== (m === 'system')) await ctx.call({ type: 'set_system_proxy', enabled: m === 'system' })
      if (ctx.snap?.conn.vpn_mode) await ctx.call({ type: 'set_vpn_mode', enabled: false })
    } catch {
      // the call already explained it
    }
  }
  const [autostart, setAuto] = useState<boolean | null>(null)
  useEffect(() => {
    void getAutostart().then(setAuto)
  }, [])
  const [upd, setUpd] = useState<UpdateState | null>(null)
  const [checking, setChecking] = useState(false)
  const [updNote, setUpdNote] = useState('')
  useEffect(() => {
    if (updates.available) void updates.state().then(setUpd).catch(() => {})
  }, [])
  const checkNow = async () => {
    setChecking(true)
    setUpdNote('')
    try {
      const found = await updates.check()
      if (found) {
        setUpdNote(t('TunRay {v} is available', { v: found.version }))
        openUpdate(found)
      } else setUpdNote(t('You have the latest version.'))
    } catch (e) {
      setUpdNote(String(e))
    } finally {
      setChecking(false)
    }
  }
  const put = (patch: Partial<SettingsT>, done?: string) => settings && save({ ...settings, ...patch }, done)
  const subs = ctx.snap?.subs ?? []

  return (
    <div className="pg flat set">
      <PageHead title={t('Settings')} sub={t('Changes save as you make them')} />
      <div className="set-body">
        <nav className="set-nav" aria-label={t('Settings sections')}>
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

            <Section id="connection" title={t('Connection')} desc={t('Who uses the connection once you connect. You can also switch this in the sidebar.')}>
              <div className="tiles" role="radiogroup" aria-label={t('Who uses the connection')}>
                <button className="tile" role="radio" aria-checked={mode === 'ports'} disabled={ctx.engineDown} onClick={() => mode !== 'ports' && void setMode('ports')}>
                  <span className="tile-ic">
                    <Plug size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.ports}</b>
                  <small>{t('Only apps you point at the local ports. Windows settings stay as they are.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <button className="tile" role="radio" aria-checked={mode === 'system'} disabled={ctx.engineDown} onClick={() => mode !== 'system' && void setMode('system')}>
                  <span className="tile-ic">
                    <Monitor size={18} aria-hidden />
                  </span>
                  <b>{MODE_LABEL.system}</b>
                  <small>{t('Sets the Windows proxy, so browsers and most apps use it. Your old setting comes back when you disconnect, even after a crash.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
                <button className="tile" role="radio" aria-checked={mode === 'vpn'} disabled={ctx.engineDown} onClick={() => mode !== 'vpn' && void setMode('vpn')}>
                  <span className="tile-ic">
                    <ShieldCheck size={18} aria-hidden />
                  </span>
                  <b>{t('VPN mode')}</b>
                  <small>{vpnBlock ? t("Every app, through a virtual adapter. Turn off {name} first; two VPNs can't run at once.", { name: vpnBlock.name }) : vpnMissing ? t('Every app, through a virtual adapter. Needs the TunRay service, which the installer adds.') : t('Every app, through a virtual adapter, including games and apps without proxy settings.')}</small>
                  <i className="tile-mark" aria-hidden>
                    <Check size={12} />
                  </i>
                </button>
              </div>
              <div className="srows" style={{ marginTop: 12 }}>
                <label className="srow">
                  <span>
                    <b>{t('Recover on its own')}</b>
                    <small>{t('If your server stops answering, after sleep or a network change, reconnect it, then switch to the fastest working server. The connection stays up until a replacement answers.')}</small>
                  </span>
                  <Switch checked={settings?.auto_switch ?? true} disabled={disabled} onCheckedChange={(v) => settings && save({ ...settings, auto_switch: v }, v ? t('Automatic recovery is on') : t('Automatic recovery is off: the app only reconnects the same server'))} aria-label={t('Recover on its own')} className={SWITCH_CLS} />
                </label>
                <div className="srow">
                  <span>
                    <b>{t('When the app opens')}</b>
                    <small>{t('Connect straight away, to the server you used last or the fastest one from the last test.')}</small>
                  </span>
                  <Choice
                    label={t('When the app opens')}
                    value={settings?.connect_on_launch ?? 'off'}
                    onChange={(v) => put({ connect_on_launch: v })}
                    items={[
                      { value: 'off', label: t('Wait for me') },
                      { value: 'last', label: t('Last server') },
                      { value: 'fastest', label: t('Fastest') },
                    ]}
                  />
                </div>
                {autostart != null && (
                  <label className="srow">
                    <span>
                      <b>{t('Start with Windows')}</b>
                      <small>{t('Opens quietly in the tray when you sign in.')}</small>
                    </span>
                    <Switch
                      checked={autostart}
                      onCheckedChange={(v) =>
                        void setAutostart(v)
                          .then(() => setAuto(v))
                          .catch(() => toast.error(t("Couldn't change the Windows start-up setting")))
                      }
                      aria-label={t('Start with Windows')}
                      className={SWITCH_CLS}
                    />
                  </label>
                )}
                <div className="srow col">
                  <span>
                    <b>{t('Windows proxy exceptions')}</b>
                    <small>{t('Addresses that skip the proxy in Whole PC mode. Separate them with semicolons; * matches anything.')}</small>
                  </span>
                  <BypassField value={settings?.bypass ?? ''} disabled={disabled} onCommit={(v) => put({ bypass: v }, t('Exceptions saved'))} />
                </div>
              </div>
            </Section>

            <Section id="subscriptions" title={t('Subscriptions')} desc={t('Provider links the app downloads again to keep your server list current.')}>
              <Subscriptions subs={subs} call={ctx.call} disabled={ctx.engineDown} onAdd={ctx.addServers} />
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
                      onChange={(v) => {
                        if (v === 'custom') {
                          setCustomOpen(true)
                          setHoursDraft(String(presetHours && autoHours ? autoHours : 8))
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
                      <label className="field hours">
                        <input
                          type="number"
                          min={1}
                          max={168}
                          step={1}
                          value={hoursDraft ?? String(autoHours || '')}
                          disabled={disabled}
                          aria-label={t('Hours between updates')}
                          onChange={(e) => setHoursDraft(e.target.value)}
                          onBlur={commitHours}
                          onKeyDown={(e) => e.key === 'Enter' && commitHours()}
                        />
                        <span aria-hidden>{t('hours')}</span>
                      </label>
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
                  <PortField label={t('SOCKS5 port')} value={settings?.socks_port ?? 10880} disabled={disabled} onCommit={(v) => put({ socks_port: v }, t('Port saved'))} />
                </div>
                <div className="srow">
                  <span>
                    <b>{t('HTTP port')}</b>
                    <small>{t('For browsers, terminals and apps with an HTTP proxy setting.')}</small>
                  </span>
                  <PortField label={t('HTTP port')} value={settings?.http_port ?? 10881} disabled={disabled} onCommit={(v) => put({ http_port: v }, t('Port saved'))} />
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

            <Section id="testing" title={t('Testing')} desc={t('How real-delay tests run through each server.')}>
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
                  <Slider label={t('Timeout')} min={2} max={30} value={settings?.test_timeout_secs ?? 6} display={(v) => `${v} s`} disabled={disabled} onCommit={(v) => settings && save({ ...settings, test_timeout_secs: v })} />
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
                      const on = settings?.probe_url === pr.url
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
                      <span className="field grow">
                        <input value={probe} onChange={(e) => setProbe(e.target.value)} aria-label={t('Custom test address')} placeholder="https://example.com/generate_204" disabled={disabled} spellCheck={false} autoFocus={draft != null} />
                      </span>
                      <button className="btn primary" type="submit" disabled={disabled || !probe.trim() || probe.trim() === settings?.probe_url}>
                        {t('Save')}
                      </button>
                    </form>
                  )}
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
                    <small>{t('Quits the app when you are not connected. While connected it stays in the tray so the connection stays up; quit from the tray menu to disconnect.')}</small>
                  </span>
                </div>
              </div>
            </Section>

            <Section id="privacy" title={t('Privacy')} desc={t('What the app does on its own, in plain words.')}>
              <ul className="checks">
                <li>
                  <Check size={14} aria-hidden />
                  {t('Your servers, rules and activity stay on this computer.')}
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  {t('One small reachability check through your server every 30 seconds, only while connected.')}
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  {t("When a connection fails, one direct check to the test address and to 1.1.1.1, to tell whether your internet, your network or the server is the problem.")}
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  {t('Copied logs hide IP addresses unless you turn that off.')}
                </li>
                <li>
                  <Check size={14} aria-hidden />
                  {t('Checks GitHub for a new version every 6 hours. You can turn this off under About.')}
                </li>
                <li className="no">
                  <X size={14} aria-hidden />
                  {t('No IP-lookup services and no analytics.')}
                </li>
              </ul>
            </Section>

            <Section id="keyboard" title={t('Keyboard')} desc={t('Everything you can do with the mouse also works from the keyboard.')}>
              <dl className="keys">
                {shortcuts().map(([keys, what]) => (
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

            <Section id="about" title={t('About')} desc={t('A desktop client for your own Xray servers.')}>
              <div className="about-mark">
                <img src={logo} alt="" width={52} height={52} />
                <span>
                  <b>TunRay</b>
                  <small>{t('Version {v}', { v: upd?.current ?? __APP_VERSION__ })} · GPL-3.0</small>
                </span>
              </div>
              {upd && (
                <div className="srows">
                  <label className="srow">
                    <span>
                      <b>{t('Check for updates')}</b>
                      <small>{t('Looks for a new version on GitHub every 6 hours and asks before installing it.')}</small>
                    </span>
                    <Switch
                      checked={upd.check}
                      onCheckedChange={(v) =>
                        void updates
                          .setCheck(v)
                          .then(() => setUpd({ ...upd, check: v }))
                          .catch(() => toast.error(t("Couldn't save that setting")))
                      }
                      aria-label={t('Check for updates')}
                      className={SWITCH_CLS}
                    />
                  </label>
                  <div className="srow">
                    <span>
                      <b>{t('Check now')}</b>
                      <small aria-live="polite">{updNote || (upd.portable ? t('This copy runs without installing; updates come as a new zip.') : t('Updates install in about a minute and keep your servers and settings.'))}</small>
                    </span>
                    <button className="btn ghost" disabled={checking} onClick={() => void checkNow()}>
                      {checking ? t('Checking…') : t('Check now')}
                    </button>
                  </div>
                </div>
              )}
            </Section>
          </div>
        </div>
      </div>
    </div>
  )
}
