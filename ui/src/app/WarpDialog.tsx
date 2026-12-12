// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { Cloud, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Choice } from './controls'
import { known, t } from './i18n'
import type { Request } from './types'
import { useDark } from './theme'

type Call = <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
type Http = 'h2' | 'h3'

/** What the engine accepts as an SNI: a host name with a dot, not an address. Empty means Cloudflare's own. */
export function sniOk(sni: string) {
  const s = sni.trim().replace(/\.$/, '')
  if (!s) return true
  if (s.length > 253 || !s.includes('.') || /^[\d.]+$/.test(s) || s.includes(':')) return false
  return s.split('.').every((l) => /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/.test(l))
}

/** HTTP version and SNI, shared by adding a WARP server and changing one. */
function WarpFields({ http, sni, onHttp, onSni, disabled }: { http: Http; sni: string; onHttp: (v: Http) => void; onSni: (v: string) => void; disabled?: boolean }) {
  const ok = sniOk(sni)
  return (
    <>
      <div className="warp-row">
        <span>{t('Transport')}</span>
        <Choice
          label={t('Transport')}
          value={http}
          onChange={onHttp}
          disabled={disabled}
          items={[
            { value: 'h2', label: 'HTTP/2' },
            { value: 'h3', label: 'HTTP/3' },
          ]}
        />
      </div>
      <p className="link-seen">{http === 'h2' ? t('HTTP/2 runs over TCP and gets through most filters. Pick it if HTTP/3 fails.') : t('HTTP/3 runs over QUIC (UDP). It is faster where UDP is open.')}</p>
      <label>
        {t('SNI')}
        <input value={sni} onChange={(e) => onSni(e.target.value)} placeholder="chatgpt.com" spellCheck={false} dir="ltr" disabled={disabled} aria-invalid={!ok || undefined} aria-describedby="warp-sni-note" />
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
  const [http, setHttp] = useState<Http>('h2')
  const [sni, setSni] = useState('chatgpt.com')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const ok = sniOk(sni) && name.trim().length <= 80

  const add = async () => {
    if (!ok || busy) return
    setBusy(true)
    setError('')
    try {
      const r = await call<{ id: string }>({ type: 'add_warp', name: name.trim(), http2: http === 'h2', sni: sni.trim() }, { quiet: true })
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
      <WarpFields http={http} sni={sni} onHttp={setHttp} onSni={setSni} disabled={busy} />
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

/** Changes a WARP server's HTTP version and SNI. The keys stay. */
export function WarpSettingsDialog({
  server,
  call,
  onClose,
  onSaved,
}: {
  server: { id: string; name: string; warp?: { http2: boolean; sni: string } | null } | null
  call: Call
  onClose: () => void
  onSaved: (oldId: string, newId: string) => void
}) {
  const dark = useDark()
  const start = (s: NonNullable<typeof server>): { for: string; http: Http; sni: string; error?: string } => ({ for: s.id, http: s.warp?.http2 === false ? 'h3' : 'h2', sni: s.warp?.sni ?? '' })
  const [draft, setDraft] = useState<{ for: string; http: Http; sni: string; error?: string } | null>(null)
  const [saving, setSaving] = useState(false)
  const cur = server && draft?.for === server.id ? draft : server ? start(server) : null
  const changed = !!server && !!cur && (cur.http !== start(server).http || cur.sni.trim() !== start(server).sni)

  const save = async () => {
    if (!server || !cur || !changed || !sniOk(cur.sni) || saving) return
    setSaving(true)
    try {
      const r = await call<{ id: string }>({ type: 'edit_warp', id: server.id, http2: cur.http === 'h2', sni: cur.sni.trim() }, { quiet: true })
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
            <WarpFields http={cur.http} sni={cur.sni} onHttp={(http) => setDraft({ ...cur, http, error: undefined })} onSni={(sni) => setDraft({ ...cur, sni, error: undefined })} disabled={saving} />
            {cur.error && (
              <p className="auth-err" role="alert">
                {cur.error}
              </p>
            )}
            <div className="add-foot">
              <button type="button" className="btn ghost" onClick={onClose}>
                {t('Cancel')}
              </button>
              <button type="submit" className="btn primary" disabled={!changed || !sniOk(cur.sni) || saving}>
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
