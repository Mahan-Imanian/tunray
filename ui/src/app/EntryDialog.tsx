// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { Loader2, Waypoints } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { Choice } from './controls'
import { entriesFor } from './entry'
import { known, ms, t } from './i18n'
import { Picker } from './Picker'
import type { Request, ServerView, SubView } from './types'
import { useDark } from './theme'

type Draft = { for: string[]; entry: string; always: boolean; error?: string }

/** Picks the server that carries the connection of one or more servers that aren't from a subscription. */
export function EntryDialog({ ids, subs, servers, call, onClose }: { ids: string[] | null; subs: SubView[]; servers: ServerView[]; call: <T = unknown>(req: Request, opts?: { quiet?: boolean }) => Promise<T>; onClose: () => void }) {
  const dark = useDark()
  const [draft, setDraft] = useState<Draft | null>(null)
  const [saving, setSaving] = useState(false)
  // Kept while the dialog closes, so its text doesn't change on the way out.
  const [shown, setShown] = useState<string[]>([])
  if (ids && ids !== shown) setShown(ids)
  const picked = servers.filter((s) => shown.includes(s.id))
  const first = picked[0]?.entry
  // Servers with different entries start from none, so saving is a choice.
  const same = picked.every((s) => (s.entry?.id ?? '') === (first?.id ?? '') && !!s.entry?.always === !!first?.always)
  const was = same && first ? { entry: first.id, always: first.always } : { entry: '', always: false }
  const cur: Draft = draft?.for === shown ? draft : { for: shown, ...was }
  const choices = entriesFor(shown, servers, subs)
  const changed = !same || cur.entry !== was.entry || (!!cur.entry && cur.always !== was.always)
  const lost = !!cur.entry && !servers.some((s) => s.id === cur.entry)

  const save = async () => {
    if (!ids || !changed || lost || saving) return
    setSaving(true)
    try {
      await call({ type: 'set_entry', ids, entry: cur.entry, always: !!cur.entry && cur.always }, { quiet: true })
      onClose()
    } catch (e) {
      setDraft({ ...cur, error: known(String(e).replace(/^Error: /, '')) })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={ids != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            <Waypoints size={16} aria-hidden /> {t('Entry server')}
          </DialogTitle>
          <DialogDescription>{shown.length === 1 ? t('{name} can be reached through another server, such as WARP, when this network blocks it.', { name: picked[0]?.name ?? '' }) : t('These {n} servers can be reached through another server, such as WARP, when this network blocks them.', { n: shown.length })}</DialogDescription>
        </div>
        <form
          className="auth-form sub-form"
          onSubmit={(e) => {
            e.preventDefault()
            void save()
          }}
        >
          <div className="sub-fields">
            <div className="auth-field">
              <span id="entry-pick">{t('Go through')}</span>
              <Picker
                aria-labelledby="entry-pick"
                value={cur.entry}
                onChange={(entry) => setDraft({ ...cur, entry, error: undefined })}
                items={[
                  { value: '', label: t('None: always connect directly') },
                  ...(cur.entry && !choices.some((s) => s.id === cur.entry) ? [{ value: cur.entry, label: servers.find((s) => s.id === cur.entry)?.name ?? t('A server that is no longer in your list') }] : []),
                  ...choices.map((s) => ({ value: s.id, label: s.name, hint: [s.group, s.protocol].filter(Boolean).join(' · '), meta: s.real?.result === 'ok' ? ms(s.real.ms) : s.real?.result === 'failed' ? <i>{t('failed')}</i> : undefined })),
                ]}
              />
            </div>
            {cur.entry ? (
              <>
                <div className="auth-field">
                  <span>{t('When')}</span>
                  <Choice
                    full
                    label={t('When')}
                    value={cur.always ? 'always' : 'needed'}
                    onChange={(v) => setDraft({ ...cur, always: v === 'always', error: undefined })}
                    items={[
                      { value: 'needed', label: t('Only when needed') },
                      { value: 'always', label: t('Always') },
                    ]}
                  />
                </div>
                <p className={`link-seen${lost ? ' no' : ''}`}>
                  {lost
                    ? t('The entry server was removed. Pick another one or none.')
                    : cur.always
                      ? t("TunRay never connects directly. If the entry server is removed, the server doesn't connect until you pick another.")
                      : t('TunRay tries the direct way first and remembers what works on each network.')}
                </p>
              </>
            ) : (
              !choices.length && <p className="link-seen">{t('There is no server to go through yet. Add a WARP server or another server first.')}</p>
            )}
          </div>
          {cur.error && (
            <p className="auth-err" role="alert">
              {cur.error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="submit" className="btn primary" disabled={!changed || lost || saving}>
              {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {t('Save')}
            </button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
