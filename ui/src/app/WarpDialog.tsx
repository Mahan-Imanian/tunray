// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { Cloud, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Switch } from '@/components/ui/switch'
import { Choice } from './controls'
import { known, t } from './i18n'
import type { Request, ServerView } from './types'
import { useDark } from './theme'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
type Options = { http2: boolean; sni: string; ipv6: boolean; stun: boolean }

/** A new HTTP/3 connection starts with a STUN request unless the user turns that off. */
const NEW: Options = { http2: true, sni: 'chatgpt.com', ipv6: false, stun: true }

/** What the engine accepts as an SNI: a host name with a dot, not an address. Empty means Cloudflare's own. */
function sniOk(sni: string) {
  const s = sni.trim().replace(/\.$/, '')
  if (!s) return true
  if (s.length > 253 || !s.includes('.') || /^[\d.]+$/.test(s) || s.includes(':')) return false
  return s.split('.').every((l) => /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/.test(l))
}

/** How a WARP server connects, shared by adding one and changing one. */
function WarpFields({ value, onChange, disabled }: { value: Options; onChange: (v: Options) => void; disabled?: boolean }) {
  const ok = sniOk(value.sni)
  return (
    <>
      <div className="warp-row">
        <span>{t('Transport')}</span>
        <Choice
          label={t('Transport')}
          value={value.http2 ? 'h2' : 'h3'}
          onChange={(v) => onChange({ ...value, http2: v === 'h2' })}
          disabled={disabled}
          items={[
            { value: 'h2', label: 'HTTP/2' },
            { value: 'h3', label: 'HTTP/3' },
          ]}
        />
      </div>
      <p className="link-seen">{value.http2 ? t('HTTP/2 runs over TCP. If it fails, try HTTP/3.') : t('HTTP/3 runs over QUIC (UDP). If it fails, try HTTP/2.')}</p>
      {!value.http2 && (
        <>
          <div className="warp-row">
            <span id="warp-stun">{t('Start like a call (STUN)')}</span>
            <Switch checked={value.stun} disabled={disabled} onCheckedChange={(stun) => onChange({ ...value, stun })} aria-labelledby="warp-stun" aria-describedby="warp-stun-note" className="data-checked:bg-[var(--accent)]" />
          </div>
          <p id="warp-stun-note" className="link-seen">
            {t("Sends a packet like the start of a call first. It helps on networks that cut UDP they don't recognise.")}
          </p>
        </>
      )}
      <div className="warp-row">
        <span>{t('WARP address')}</span>
        <Choice
          label={t('WARP address')}
          value={value.ipv6 ? 'v6' : 'v4'}
          onChange={(v) => onChange({ ...value, ipv6: v === 'v6' })}
          disabled={disabled}
          items={[
            { value: 'v4', label: 'IPv4' },
            { value: 'v6', label: 'IPv6' },
          ]}
        />
      </div>
      {value.ipv6 && <p className="link-seen">{t('IPv6 can work where IPv4 is blocked. Your internet provider must give you IPv6.')}</p>}
      <label>
        {t('SNI')}
        <input value={value.sni} onChange={(e) => onChange({ ...value, sni: e.target.value })} placeholder="chatgpt.com" spellCheck={false} dir="ltr" disabled={disabled} aria-invalid={!ok || undefined} aria-describedby="warp-sni-note" />
      </label>
      <p id="warp-sni-note" className={`link-seen${ok ? '' : ' no'}`} aria-live="polite">
        {ok ? t("The domain the network sees in the TLS hello. A site that's allowed where you are, such as chatgpt.com, often gets through. Leave it empty for Cloudflare's own.") : t('The SNI must be a domain name, such as chatgpt.com')}
      </p>
    </>
  )
}

/** The WARP source in the Add dialog: asks Cloudflare for new keys and adds a WARP MASQUE server. */
export function WarpAdd({ call, demo, onAdded }: { call: Call; demo: boolean; onAdded: (id: string) => void }) {
  const [name, setName] = useState('')
  const [options, setOptions] = useState(NEW)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const ok = sniOk(options.sni) && name.trim().length <= 80

  const add = async () => {
    if (!ok || busy) return
    setBusy(true)
    setError('')
    try {
      const r = await call<{ id: string }>({ type: 'add_warp', name: name.trim(), ...options, sni: options.sni.trim() }, { quiet: true })
      setName('')
      onAdded(r.id)
    } catch (e) {
      setError(known(String(e)))
    } finally {
      setBusy(false)
    }
  }

  return (
    <form
      className="auth-form add-warp"
      onSubmit={(e) => {
        e.preventDefault()
        void add()
      }}
    >
      <p className="add-note">{t("Cloudflare WARP over MASQUE. TunRay asks Cloudflare for a new set of WARP keys for this PC, and nothing else. Use it on its own, or as the entry server of a subscription in that subscription's options.")}</p>
      <label>
        {t('Name')}
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="WARP" maxLength={80} disabled={busy} />
      </label>
      <WarpFields value={options} onChange={setOptions} disabled={busy} />
      {error && (
        <p className="auth-err" role="alert">
          {error}
        </p>
      )}
      <div className="add-foot">
        <button type="submit" className="btn primary" disabled={!ok || busy || demo}>
          {busy ? <Loader2 size={14} className="animate-spin" aria-hidden /> : <Cloud size={14} aria-hidden />}
          {busy ? t('Getting WARP keys…') : t('Get WARP keys and add')}
        </button>
      </div>
    </form>
  )
}

/** Changes how a WARP server connects. The keys stay. */
export function WarpSettingsDialog({
  server,
  call,
  onClose,
  onSaved,
}: {
  server: Pick<ServerView, 'id' | 'name' | 'warp'> | null
  call: Call
  onClose: () => void
  onSaved: (oldId: string, newId: string) => void
}) {
  const dark = useDark()
  type Draft = { for: string; options: Options; error?: string }
  // HTTP/2 has no opener, so a server moved from it to HTTP/3 gets a new one's default.
  const start = (s: NonNullable<typeof server>): Draft => {
    const w = s.warp ?? NEW
    return { for: s.id, options: { http2: w.http2, sni: w.sni, ipv6: !!w.ipv6, stun: w.http2 ? NEW.stun : !!w.stun } }
  }
  const [draft, setDraft] = useState<Draft | null>(null)
  const [saving, setSaving] = useState(false)
  const cur = server && draft?.for === server.id ? draft : server ? start(server) : null
  const was = server && start(server).options
  const now = cur?.options
  const changed = !!was && !!now && (now.http2 !== was.http2 || now.sni.trim() !== was.sni || now.ipv6 !== was.ipv6 || (!now.http2 && now.stun !== was.stun))

  const save = async () => {
    if (!server || !cur || !changed || !sniOk(cur.options.sni) || saving) return
    setSaving(true)
    try {
      const r = await call<{ id: string }>({ type: 'edit_warp', id: server.id, ...cur.options, sni: cur.options.sni.trim() }, { quiet: true })
      onSaved(server.id, r.id)
    } catch (e) {
      setDraft({ ...cur, error: known(String(e)) })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={server != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <Cloud size={16} aria-hidden /> {t('WARP settings for {name}', { name: server?.name ?? '' })}
          </DialogTitle>
          <DialogDescription>{t('The keys stay the same. Old test results are cleared.')}</DialogDescription>
        </div>
        {cur && (
          <form
            className="auth-form"
            onSubmit={(e) => {
              e.preventDefault()
              void save()
            }}
          >
            <WarpFields value={cur.options} onChange={(options) => setDraft({ for: cur.for, options })} disabled={saving} />
            {cur.error && (
              <p className="auth-err" role="alert">
                {cur.error}
              </p>
            )}
            <div className="add-foot">
              <button type="button" className="btn ghost" onClick={onClose}>
                {t('Cancel')}
              </button>
              <button type="submit" className="btn primary" disabled={!changed || !sniOk(cur.options.sni) || saving}>
                {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
                {t('Save')}
              </button>
            </div>
          </form>
        )}
      </DialogContent>
    </Dialog>
  )
}
