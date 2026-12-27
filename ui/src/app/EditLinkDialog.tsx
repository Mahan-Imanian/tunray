// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import { Link2, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { known, t } from './i18n'
import { describe } from './importing'
import type { ExportedLinks, Request } from './types'
import { useDark } from './theme'

/**
 * Edits a server through its share link: a light way to fix one setting without removing and adding it again. The
 * engine keeps the server's name and group, and drops test results measured with the old details.
 */
export function EditLinkDialog({
  server,
  fromSub,
  onClose,
  onSaved,
  call,
}: {
  server: { id: string; name: string } | null
  /** The server belongs to a subscription, whose next update brings its own version back. */
  fromSub: boolean
  onClose: () => void
  onSaved: (oldId: string, newId: string) => void
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
}) {
  const dark = useDark()
  // The link as loaded and as edited, tagged with the server it belongs to, so each opening starts fresh.
  const [draft, setDraft] = useState<{ for: object; original: string; text: string; error?: string } | null>(null)
  const [saving, setSaving] = useState(false)
  const cur = server && draft?.for === server ? draft : null

  useEffect(() => {
    if (!server) return
    let live = true
    const req = server
    call<ExportedLinks>({ type: 'export_links', ids: [req.id] }, { quiet: true })
      .then((r) => {
        if (!live) return
        const link = r.links[0] ?? ''
        setDraft({ for: req, original: link, text: link, error: link ? undefined : t("OpenVPN servers and HTTP proxies can't be shared as a link. Share an OpenVPN server's .ovpn file instead.") })
      })
      .catch((e) => live && setDraft({ for: req, original: '', text: '', error: known(String(e)) }))
    return () => {
      live = false
    }
  }, [server, call])

  const text = cur?.text ?? ''
  const seen = cur ? describe(text) : null
  const one = seen?.ok && seen.links === 1 && !/^\s*remote\s/m.test(text)
  const note = !cur || !text.trim() ? null : one ? seen?.label : seen?.ok && (seen.links ?? 0) > 1 ? t('Paste one link only') : t("This doesn't look like a server link.")
  const changed = !!cur && text.trim() !== cur.original.trim()

  const save = async () => {
    if (!server || !cur || !one || !changed || saving) return
    setSaving(true)
    try {
      const r = await call<{ id: string }>({ type: 'replace_server', id: server.id, link: text.trim() }, { quiet: true })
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
            <Link2 size={16} aria-hidden /> {t('Edit the link of {name}', { name: server?.name ?? '' })}
          </DialogTitle>
          <DialogDescription>{t('Change any part of the link, such as the address, port or SNI. The name and group stay as they are, and old test results are cleared.')}</DialogDescription>
        </div>
        <div className="auth-form">
          {!cur ? (
            <p className="trust-note">
              <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Loading the link…')}
            </p>
          ) : (
            cur.original && (
              <textarea
                className="link-edit"
                autoFocus
                value={text}
                onChange={(e) => setDraft({ ...cur, text: e.target.value, error: undefined })}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
                    e.preventDefault()
                    void save()
                  }
                }}
                aria-label={t('Server link')}
                aria-describedby="link-seen"
                spellCheck={false}
              />
            )
          )}
          {note && (
            <p id="link-seen" className={`link-seen${one ? '' : ' no'}`} aria-live="polite">
              {note}
            </p>
          )}
          {fromSub && cur?.original && <p className="trust-note">{t('This server comes from a subscription. Its next update brings back the version from your provider.')}</p>}
          {cur?.error && (
            <p className="auth-err" role="alert">
              {cur.error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="button" className="btn primary" disabled={!one || !changed || saving} onClick={() => void save()}>
              {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {t('Save link')}
            </button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
