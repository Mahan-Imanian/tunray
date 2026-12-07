// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import { Loader2, ShieldCheck } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { known, t } from './i18n'
import type { Request } from './types'
import { useDark } from './theme'

/** Pairs of hex digits with colons, the way certificate viewers show a fingerprint, in two lines. */
function pretty(sha: string) {
  const pairs = sha.toUpperCase().match(/.{2}/g) ?? []
  return [pairs.slice(0, 16).join(':'), pairs.slice(16).join(':')]
}

/**
 * Reads the certificate a server with insecure=1 shows right now and lets the user trust it. The engine saves its
 * SHA-256 as the server's pin, and Xray then accepts that certificate and no other.
 */
export function TrustDialog({
  server,
  onClose,
  onSaved,
  call,
}: {
  server: { id: string; name: string } | null
  onClose: () => void
  onSaved: (id: string) => void
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
}) {
  const dark = useDark()
  // What was read, tagged with the request it answers, so each opening starts empty and reads the certificate again.
  const [read, setRead] = useState<{ for: object; sha?: string; error?: string } | null>(null)
  const [saving, setSaving] = useState(false)
  const cur = server && read?.for === server ? read : null
  const sha = cur?.sha ?? null
  const error = cur?.error ?? ''
  const busy = (server != null && cur == null) || saving

  useEffect(() => {
    if (!server) return
    let live = true
    const req = server
    call<{ sha256: string }>({ type: 'cert_fingerprint', id: req.id }, { quiet: true })
      .then((r) => live && setRead({ for: req, sha: r.sha256 }))
      .catch((e) => live && setRead({ for: req, error: known(String(e)) }))
    return () => {
      live = false
    }
  }, [server, call])

  const trust = async () => {
    if (!server || !sha || busy) return
    setSaving(true)
    try {
      await call({ type: 'pin_certificate', id: server.id, sha256: sha }, { quiet: true })
      onSaved(server.id)
    } catch (e) {
      setRead({ for: server, sha, error: known(String(e)) })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={server != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <ShieldCheck size={16} aria-hidden /> {t('Trust the certificate of {name}?', { name: server?.name ?? '' })}
          </DialogTitle>
          <DialogDescription>{t("This server's link turns certificate checks off, which Xray no longer allows. TunRay can trust the certificate the server shows now, and refuse any other from then on.")}</DialogDescription>
        </div>
        <div className="auth-form">
          {sha ? (
            <>
              <span className="trust-label">{t('SHA-256 fingerprint')}</span>
              <code className="trust-sha" aria-label={t('SHA-256 fingerprint')}>
                {pretty(sha).map((l, i) => (
                  <span key={i}>{l}</span>
                ))}
              </code>
              <p className="trust-note">{t('Trust it only if you expect this server to use its own certificate. If someone on the network was in the way just now, this is their certificate. To be sure, compare it with the fingerprint your provider gives.')}</p>
            </>
          ) : (
            !error && (
              <p className="trust-note">
                <Loader2 size={14} className="animate-spin" aria-hidden /> {t('Reading the certificate…')}
              </p>
            )
          )}
          {error && (
            <p className="auth-err" role="alert">
              {error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="button" className="btn primary" disabled={busy || !sha} onClick={() => void trust()}>
              {busy && sha && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {t('Trust certificate')}
            </button>
          </div>
        </div>
      </DialogContent>
    </Dialog>
  )
}
