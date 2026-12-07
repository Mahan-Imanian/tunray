// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useEffect, useState } from 'react'
import { KeyRound, Loader2 } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { t } from './i18n'
import type { Request } from './types'
import { useDark } from './theme'

/** The engine stores the password protected for this Windows account. */
export function AuthDialog({
  server,
  onClose,
  onSaved,
  call,
}: {
  server: { id: string; name: string; then?: boolean } | null
  onClose: () => void
  onSaved: (id: string) => void
  call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T>
}) {
  const dark = useDark()
  const [user, setUser] = useState('')
  const [pass, setPass] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => {
    if (server) {
      setUser('')
      setPass('')
      setError('')
      setBusy(false)
    }
  }, [server])

  const save = async () => {
    if (!server || busy || !user.trim()) return
    setBusy(true)
    setError('')
    try {
      await call({ type: 'set_server_auth', id: server.id, username: user, password: pass }, { quiet: true })
      onSaved(server.id)
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
  }

  return (
    <Dialog open={server != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <KeyRound size={16} aria-hidden /> {t('Sign in to {name}', { name: server?.name ?? '' })}
          </DialogTitle>
          <DialogDescription>{t('This OpenVPN server asks for a username and password. TunRay keeps the password encrypted for your Windows account.')}</DialogDescription>
        </div>
        <form
          className="auth-form"
          onSubmit={(e) => {
            e.preventDefault()
            void save()
          }}
        >
          <label>
            <span>{t('Username')}</span>
            <input autoFocus autoComplete="username" value={user} onChange={(e) => setUser(e.target.value)} spellCheck={false} />
          </label>
          <label>
            <span>{t('Password')}</span>
            <input type="password" autoComplete="current-password" value={pass} onChange={(e) => setPass(e.target.value)} />
          </label>
          {error && (
            <p className="auth-err" role="alert">
              {error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="submit" className="btn primary" disabled={busy || !user.trim()}>
              {busy && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {server?.then ? t('Save and connect') : t('Save')}
            </button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
