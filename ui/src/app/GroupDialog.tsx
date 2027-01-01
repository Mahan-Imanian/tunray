// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

import { useState } from 'react'
import { FolderPlus, Loader2, Pencil } from 'lucide-react'
import { Dialog, DialogContent, DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { known, t } from './i18n'
import type { Request } from './types'
import { useDark } from './theme'

/** `rename`: the group to rename. `ids`: servers that go into the new group. */
export type GroupAsk = { rename?: string; ids?: string[] }

/** Names a new group, or renames one. */
export function GroupDialog({ ask, onClose, onDone, call }: { ask: GroupAsk | null; onClose: () => void; onDone: (name: string, ask: GroupAsk) => void; call: <T>(req: Request, opts?: { quiet?: boolean }) => Promise<T> }) {
  const dark = useDark()
  const [draft, setDraft] = useState<{ for: GroupAsk; name: string; error?: string } | null>(null)
  const [saving, setSaving] = useState(false)
  // Kept while the dialog closes, so its text doesn't change on the way out.
  const [shown, setShown] = useState<GroupAsk>({})
  if (ask && ask !== shown) setShown(ask)
  const cur = draft?.for === shown ? draft : { for: shown, name: shown.rename ?? '' }
  const name = cur.name.trim()

  const save = async () => {
    if (!ask || !name || saving) return
    if (name === ask.rename) return onClose()
    setSaving(true)
    try {
      if (ask.rename) await call({ type: 'rename_group', name: ask.rename, to: name }, { quiet: true })
      else if (ask.ids) await call({ type: 'move_servers', ids: ask.ids, group: name }, { quiet: true })
      else await call({ type: 'create_group', name }, { quiet: true })
      onDone(name, ask)
    } catch (e) {
      setDraft({ for: ask, name: cur.name, error: known(String(e).replace(/^Error: /, '')) })
    } finally {
      setSaving(false)
    }
  }

  return (
    <Dialog open={ask != null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className={`hy-dlg auth-dlg${dark}`}>
        <div className="add-head">
          <DialogTitle>
            {shown.rename ? <Pencil size={16} aria-hidden /> : <FolderPlus size={16} aria-hidden />} {shown.rename ? t('Rename group') : t('New group')}
          </DialogTitle>
          <DialogDescription>
            {shown.rename ? t('Its servers stay in it.') : shown.ids ? (shown.ids.length === 1 ? t('The selected server moves into it.') : t('The {n} selected servers move into it.', { n: shown.ids.length })) : t('Servers you add by hand can go into it, apart from your subscriptions.')}
          </DialogDescription>
        </div>
        <form
          className="auth-form"
          onSubmit={(e) => {
            e.preventDefault()
            void save()
          }}
        >
          <label>
            {t('Group name')}
            <input autoFocus value={cur.name} maxLength={80} spellCheck={false} dir="auto" onFocus={(e) => e.target.select()} onChange={(e) => setDraft({ for: shown, name: e.target.value })} />
          </label>
          {draft?.for === shown && draft.error && (
            <p className="auth-err" role="alert">
              {draft.error}
            </p>
          )}
          <div className="add-foot">
            <button type="button" className="btn ghost" onClick={onClose}>
              {t('Cancel')}
            </button>
            <button type="submit" className="btn primary" disabled={!name || saving}>
              {saving && <Loader2 size={14} className="animate-spin" aria-hidden />}
              {shown.rename ? t('Rename') : t('Create group')}
            </button>
          </div>
        </form>
      </DialogContent>
    </Dialog>
  )
}
