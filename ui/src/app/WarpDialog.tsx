// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useRef, useState, type FocusEvent } from 'react'
import { ArrowLeft, Cloud, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Switch } from '@/components/ui/switch'
import { Choice } from './controls'
import { getLang, known, t } from './i18n'
import { ago } from './rows'
import { SYSTEM } from './system'
import type { Request, ScoutView, ServerView, WarpLaneId } from './types'
import { Picker } from './Picker'
import { useDark } from './theme'
import { useKeepFocus } from './useKeepFocus'
import { WarpSetup } from './WarpSetup'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
type Family = 'v4' | 'v6' | 'own'
type Options = { wireguard: boolean; http2: boolean; sni: string; family: Family; address: string; opener: boolean; stun: boolean; decoy: boolean; port: number }
type Saved = NonNullable<ServerView['warp']>

/** The ports WARP answers WireGuard on. The first is the usual one. */
const WG_PORTS = [
  2408, 500, 1701, 4500, 854, 859, 864, 878, 880, 890, 891, 894, 903, 908, 928, 934, 939, 942, 943, 945, 946, 955, 968, 987, 988, 1002, 1010, 1014, 1018, 1070, 1074, 1180, 1387, 1843, 2371, 2506, 3138, 3476, 3581, 3854, 4177, 4198, 4233,
  5279, 5956, 7103, 7152, 7156, 7281, 7559, 8319, 8742, 8854, 8886,
]
/** The ports WARP answers MASQUE on. The first is the usual one. */
const MASQUE_PORTS = [443, 8095, 1701, 4500, 4443, 8443, 500]
const portsOf = (wireguard: boolean) => (wireguard ? WG_PORTS : MASQUE_PORTS)
/** MASQUE over HTTP/2 is only known to answer on 443, so it has no port choice. */
const portFor = (o: Pick<Options, 'wireguard' | 'http2' | 'port'>) => (!o.wireguard && o.http2 ? MASQUE_PORTS[0] : o.port)
/** What the engine calls WireGuard's second address. Here it's an address like any other. */
const WG_SECOND = '188.114.96.1'

const NEW: Options = { wireguard: false, http2: true, sni: 'chatgpt.com', family: 'v4', address: '', opener: true, stun: false, decoy: false, port: MASQUE_PORTS[0] }

/** What the engine accepts as an SNI: a host name with a dot, not an address. Empty means Cloudflare's own. */
function sniOk(sni: string) {
  const s = sni.trim().replace(/\.$/, '')
  if (!s) return true
  if (s.length > 253 || !s.includes('.') || /^[\d.]+$/.test(s) || s.includes(':')) return false
  return s.split('.').every((l) => /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/.test(l))
}

/** Whether it looks like an IP address. The engine has the last word. */
function ipOk(ip: string) {
  const s = ip.trim()
  if (s.includes(':')) return /^[0-9a-f:]{3,39}$/i.test(s) && s.split(':').length <= 8
  const parts = s.split('.')
  return parts.length === 4 && parts.every((p) => /^\d{1,3}$/.test(p) && Number(p) <= 255)
}

type Field = 'warp-ip' | 'warp-sni'
/** The fields that can't be used as they are. WireGuard has no TLS hello, so the SNI doesn't count there. */
const wrongFields = (o: Options): Field[] => [...(o.family === 'own' && !ipOk(o.address) ? (['warp-ip'] as const) : []), ...(!o.wireguard && !sniOk(o.sni) ? (['warp-sni'] as const) : [])]

const request = (o: Options) => {
  const address = o.family === 'own' ? o.address.trim() : ''
  return { wireguard: o.wireguard, http2: o.http2, sni: o.wireguard ? '' : o.sni.trim(), ipv6: address ? address.includes(':') : o.family === 'v6', opener: o.opener, stun: o.wireguard && o.stun, decoy: !o.wireguard && o.http2 && o.decoy, port: portFor(o), address }
}

/** HTTP/2 has no opener, so a server moved from it to HTTP/3 gets a new one's default. */
function optionsOf(w: Saved): Options {
  const address = w.address || (w.second ? WG_SECOND : '')
  return { wireguard: !!w.wireguard, http2: w.http2, sni: w.sni, family: address ? 'own' : w.ipv6 ? 'v6' : 'v4', address, opener: w.http2 ? NEW.opener : !!w.opener, stun: !!w.stun, decoy: !!w.decoy, port: w.port || portsOf(!!w.wireguard)[0] }
}

/** How a WARP server connects, shared by adding one and changing one. A saved server stays on WireGuard or on MASQUE,
 *  since each has its own keys. */
function WarpFields({ value, onChange, wrong, onWrong, disabled, saved }: { value: Options; onChange: (v: Options) => void; wrong: Field[]; onWrong: (f: Field[]) => void; disabled?: boolean; saved?: boolean }) {
  const { wireguard, http2 } = value
  const sni = !wrong.includes('warp-sni')
  const ip = !wrong.includes('warp-ip')
  const set = (v: Partial<Options>) => {
    // A changed field is judged again later, and the other keeps its message.
    const gone: Field[] = 'sni' in v ? ['warp-sni'] : 'address' in v ? ['warp-ip'] : ['warp-ip', 'warp-sni']
    onWrong(wrong.filter((f) => !gone.includes(f)))
    onChange({ ...value, ...v })
  }
  // A field is judged once it's left, not while it's typed in. A press on a button does its own check.
  const left = (e: FocusEvent<HTMLInputElement>) => {
    const id = e.target.id as Field
    if (e.target.value && wrongFields(value).includes(id) && !(e.relatedTarget instanceof HTMLButtonElement)) onWrong([...wrong.filter((f) => f !== id), id])
  }
  return (
    <>
      {!(saved && wireguard) && (
        <div className="warp-row">
          <span>{t('Transport')}</span>
          <Choice
            label={t('Transport')}
            value={wireguard ? 'wg' : http2 ? 'h2' : 'h3'}
            onChange={(v) => set({ wireguard: v === 'wg', http2: v === 'h2', port: portFor({ wireguard: v === 'wg', http2: v === 'h2', port: (v === 'wg') !== wireguard ? portsOf(v === 'wg')[0] : value.port }) })}
            disabled={disabled}
            items={[{ value: 'h2', label: 'HTTP/2' }, { value: 'h3', label: 'HTTP/3' }, ...(saved ? [] : [{ value: 'wg', label: 'WireGuard' }])]}
          />
        </div>
      )}
      <div className="warp-row">
        <span>{t('WARP address')}</span>
        <Choice
          label={t('WARP address')}
          value={value.family}
          onChange={(family) => set({ family })}
          disabled={disabled}
          items={[
            { value: 'v4', label: 'IPv4' },
            { value: 'v6', label: 'IPv6' },
            { value: 'own', label: t('Other') },
          ]}
        />
      </div>
      {value.family === 'own' && (
        <div className="warp-row">
          <label htmlFor="warp-ip">{t('IP address')}</label>
          <input id="warp-ip" value={value.address} onChange={(e) => set({ address: e.target.value })} placeholder={wireguard ? '188.114.97.7' : '162.159.198.40'} spellCheck={false} dir="ltr" disabled={disabled} onBlur={left} aria-invalid={!ip || undefined} aria-describedby={ip ? undefined : 'warp-ip-note'} />
        </div>
      )}
      {!ip && (
        <p id="warp-ip-note" role="alert" className="link-seen no">
          {t('The address must be an IP address, such as 188.114.97.7')}
        </p>
      )}
      {(wireguard || !http2) && (
        <div className="warp-row">
          <span id="warp-port">{t('Port')}</span>
          <Picker aria-labelledby="warp-port" ltr value={String(value.port)} onChange={(p) => set({ port: Number(p) })} disabled={disabled} items={portsOf(wireguard).map((p) => ({ value: String(p), label: String(p) }))} />
        </div>
      )}
      {!wireguard && (
        <>
          <div className="warp-row">
            <label htmlFor="warp-sni">{t('Site name the network sees (SNI)')}</label>
            <input id="warp-sni" value={value.sni} onChange={(e) => set({ sni: e.target.value })} placeholder={t("Cloudflare's own")} spellCheck={false} dir="ltr" disabled={disabled} onBlur={left} aria-invalid={!sni || undefined} aria-describedby={sni ? undefined : 'warp-sni-note'} />
          </div>
          {!sni && (
            <p id="warp-sni-note" role="alert" className="link-seen no">
              {t('The SNI must be a domain name, such as chatgpt.com')}
            </p>
          )}
        </>
      )}
      {!wireguard && http2 && SYSTEM !== 'macos' && (
        <div className="warp-row">
          <span id="warp-decoy">
            {t('Show an allowed site first (decoy)')}
            <small>{t('It helps on networks that block connections by site name. Windows 10 and 11 only.')}</small>
          </span>
          <Switch checked={value.decoy} disabled={disabled} onCheckedChange={(decoy) => set({ decoy })} aria-labelledby="warp-decoy" className="data-checked:bg-[var(--accent)]" />
        </div>
      )}
      {(wireguard || !http2) && (
        <div className="warp-row">
          <span id="warp-opener">
            {wireguard && !value.stun ? t('Send random packets first') : t('Start like a call (STUN)')}
            <small>{wireguard && !value.stun ? t('It helps on networks that recognise how a WireGuard connection starts.') : t("It helps on networks that cut UDP they don't recognise.")}</small>
          </span>
          <Switch checked={value.opener} disabled={disabled} onCheckedChange={(opener) => set({ opener })} aria-labelledby="warp-opener" className="data-checked:bg-[var(--accent)]" />
        </div>
      )}
    </>
  )
}

type Draft = { name: string; options: Options }

const LANE_NAME: Record<WarpLaneId, string> = { wireguard: 'WireGuard', http2: 'HTTP/2', http3: 'HTTP/3' }

/** When the scout last checked WARP on this network, and what works here. */
function scoutLine(s: ScoutView) {
  if (!s.checked_at) return t('Not checked on this network yet')
  const when = ago(s.checked_at)
  if (!s.lane) return t('Checked on this network {when}: nothing worked', { when })
  const at = s.address.includes(':') ? `[${s.address}]:${s.port}` : `${s.address}:${s.port}`
  const way = `${LANE_NAME[s.lane]} ${getLang() === 'fa' ? `\u2066${at}\u2069` : at}`
  return t('Checked on this network {when}: {way} works', { when, way })
}

/** Puts the user on the field to fix, if there is one. */
function stopAt(wrong: Field[], onWrong: (f: Field[]) => void) {
  onWrong(wrong)
  if (wrong[0]) document.getElementById(wrong[0])?.focus()
  return wrong.length > 0
}

/** Adds a WARP server the way the user sets it, without looking for what works. */
function WarpManual({ call, demo, draft, onDraft, onAdded, onBack }: { call: Call; demo: boolean; draft: Draft; onDraft: (d: Draft) => void; onAdded: (id: string) => void; onBack: () => void }) {
  const { name, options } = draft
  const form = useRef<HTMLFormElement>(null)
  useKeepFocus(form, null)
  const [wrong, setWrong] = useState<Field[]>([])
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  const add = async () => {
    if (busy || stopAt(wrongFields(options), setWrong)) return
    setBusy(true)
    setError('')
    try {
      const r = await call<{ id: string }>({ type: 'add_warp', name: name.trim(), ...request(options) }, { quiet: true })
      onAdded(r.id)
    } catch (e) {
      setError(known(String(e)))
    } finally {
      setBusy(false)
    }
  }

  return (
    <form
      ref={form}
      className="auth-form warp-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault()
        void add()
      }}
    >
      <button type="button" className="btn link warp-back" data-main onClick={onBack} disabled={busy}>
        <ArrowLeft size={14} className="rtl:-scale-x-100" aria-hidden />
        {t('Automatic setup')}
      </button>
      <div className="warp-row">
        <label htmlFor="warp-name">{t('Name')}</label>
        <input id="warp-name" value={name} onChange={(e) => onDraft({ ...draft, name: e.target.value })} placeholder="WARP" maxLength={80} disabled={busy} />
      </div>
      <WarpFields value={options} onChange={(options) => onDraft({ ...draft, options })} wrong={wrong} onWrong={setWrong} disabled={busy} />
      {error && (
        <p className="auth-err" role="alert">
          {error}
        </p>
      )}
      <div className="add-foot">
        <button type="submit" className="btn primary" disabled={busy || demo}>
          {busy && <Loader2 size={14} className="animate-spin" aria-hidden />}
          {busy ? t('Getting WARP keys…') : t('Add WARP server')}
        </button>
      </div>
    </form>
  )
}

/** The WARP source in the Add dialog. */
export function WarpAdd({
  call,
  demo,
  servers,
  hasSubs,
  onAdded,
  onConnect,
  onOther,
}: {
  call: Call
  demo: boolean
  servers: Pick<ServerView, 'id' | 'name'>[]
  hasSubs: boolean
  onAdded: (id: string) => void
  onConnect: (id: string) => void
  onOther: () => void
}) {
  const [manual, setManual] = useState(false)
  const [draft, setDraft] = useState<Draft>({ name: '', options: NEW })
  if (manual) return <WarpManual call={call} demo={demo} draft={draft} onDraft={setDraft} onAdded={onAdded} onBack={() => setManual(false)} />
  return (
    <WarpSetup
      call={call}
      servers={servers}
      hasSubs={hasSubs}
      onConnect={onConnect}
      onOther={onOther}
      aside={
        <button type="button" className="btn link" onClick={() => setManual(true)}>
          {t('Set it up by hand')}
        </button>
      }
    />
  )
}

/** Changes how a WARP server connects, by hand or by looking for what works. The keys stay. */
export function WarpSettingsDialog({
  server,
  servers,
  scout,
  find,
  call,
  onClose,
  onSaved,
  onConnect,
}: {
  server: Pick<ServerView, 'id' | 'name' | 'warp'> | null
  servers: Pick<ServerView, 'id' | 'name'>[]
  /** What the WARP scout knows of this network, when it knows the network. */
  scout?: ScoutView | null
  /** Open on the search and start it, for a button that asked for it. */
  find: boolean
  call: Call
  onClose: () => void
  onSaved: (oldId: string, newId: string) => void
  onConnect: (id: string) => void
}) {
  const dark = useDark()
  const popup = useRef<HTMLDivElement>(null)
  return (
    <Dialog open={server != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent ref={popup} initialFocus={() => popup.current?.querySelector<HTMLElement>('[data-main]') ?? true} className={`hy-dlg auth-dlg warp-dlg${dark}`}>{server && <WarpSettings key={server.id} {...{ server, servers, scout, find, call, onClose, onSaved, onConnect }} />}</DialogContent>
    </Dialog>
  )
}

function WarpSettings({ server, servers, scout, find, call, onClose, onSaved, onConnect }: { server: Pick<ServerView, 'id' | 'name' | 'warp'> } & Omit<Parameters<typeof WarpSettingsDialog>[0], 'server'>) {
  const [was] = useState(() => (server.warp ? optionsOf(server.warp) : NEW))
  const [options, setOptions] = useState(was)
  const [finding, setFinding] = useState(find)
  const [saving, setSaving] = useState(false)
  const [error, setError] = useState('')
  const [wrong, setWrong] = useState<Field[]>([])
  const panel = useRef<HTMLFormElement>(null)
  useKeepFocus(panel, finding)
  const changed = JSON.stringify(request(options)) !== JSON.stringify(request(was))

  const save = async () => {
    if (!changed || saving || stopAt(wrongFields(options), setWrong)) return
    setSaving(true)
    setError('')
    try {
      const r = await call<{ id: string }>({ type: 'edit_warp', id: server.id, ...request(options) }, { quiet: true })
      onSaved(server.id, r.id)
    } catch (e) {
      setError(known(String(e)))
    } finally {
      setSaving(false)
    }
  }

  return (
    <>
      <div className="add-head">
        <DialogTitle>
          <bdi>{server.name}</bdi>
        </DialogTitle>
        <DialogDescription>{finding ? t('WARP setup') : t('WARP settings')}</DialogDescription>
      </div>
      {finding ? (
        <WarpSetup
          call={call}
          servers={servers}
          repair={server.id}
          autoStart
          onConnect={onConnect}
          aside={
            <button type="button" className="btn link" onClick={() => setFinding(false)}>
              {t('Settings')}
            </button>
          }
        />
      ) : (
        <form
          ref={panel}
          className="auth-form warp-form"
          noValidate
          onSubmit={(e) => {
            e.preventDefault()
            void save()
          }}
        >
          <div className="warp-tip">
            <Cloud size={16} aria-hidden />
            <span>{t('Not connecting? TunRay can find what works on your internet.')}</span>
            <button type="button" className="btn tonal" data-main disabled={saving} onClick={() => setFinding(true)}>
              {t('Find it')}
            </button>
          </div>
          {scout && <p className="warp-note">{scoutLine(scout)}</p>}
          <WarpFields saved value={options} onChange={setOptions} wrong={wrong} onWrong={setWrong} disabled={saving} />
          {error && (
            <p className="auth-err" role="alert">
              {error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="submit" className="btn primary" disabled={!changed || saving}>
              {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {t('Save')}
            </button>
          </div>
        </form>
      )}
    </>
  )
}
